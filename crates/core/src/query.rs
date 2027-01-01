//! Filters, counts and adds up, so that the AI does not have to read every
//! memory to do arithmetic.

use crate::json::Json;
use crate::store::{Access, Doc, Filter, Store};
use crate::{Result, invalid};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// One condition over the data, such as `amount>=10` or `category=food`.
#[derive(Clone, Debug)]
pub struct Condition {
    field: String,
    op: Op,
    value: String,
}

impl Condition {
    pub fn parse(s: &str) -> Result<Condition> {
        let at = s.find(['=', '<', '>', '!']);
        let Some(at) = at.filter(|i| *i > 0) else {
            return invalid(format!("bad condition {s}, use field=value, !=, <, <=, > or >="));
        };
        let (field, rest) = s.split_at(at);
        for (sign, op) in [("!=", Op::Ne), ("<=", Op::Le), (">=", Op::Ge), ("=", Op::Eq), ("<", Op::Lt), (">", Op::Gt)]
        {
            if let Some(value) = rest.strip_prefix(sign) {
                return Ok(Condition { field: field.trim().into(), op, value: value.trim().into() });
            }
        }
        invalid(format!("bad condition {s}"))
    }

    /// Numbers compare as numbers, the rest as text. A note without the field
    /// never matches.
    fn accepts(&self, d: &Doc) -> bool {
        use std::cmp::Ordering::*;
        let Some(v) = value(d, &self.field) else { return false };
        let order = match (v.num(), self.value.parse::<f64>()) {
            (Some(a), Ok(b)) => a.partial_cmp(&b),
            _ => Some(plain(v).as_str().cmp(&self.value)),
        };
        let Some(order) = order else { return false };
        match self.op {
            Op::Eq => order == Equal,
            Op::Ne => order != Equal,
            Op::Lt => order == Less,
            Op::Le => order != Greater,
            Op::Gt => order == Greater,
            Op::Ge => order != Less,
        }
    }
}

fn value<'a>(d: &'a Doc, field: &str) -> Option<&'a Json> {
    d.note.data.iter().find(|(k, _)| k == field).map(|(_, v)| v)
}

/// Text without quotes, the rest as JSON.
pub fn plain(v: &Json) -> String {
    v.str().map_or_else(|| v.to_string(), String::from)
}

#[derive(Default, Clone, Debug)]
pub struct Query {
    pub filter: Filter,
    pub conditions: Vec<Condition>,
    /// Field to add up.
    pub sum: Option<String>,
    /// Field, `tag`, `space`, `month` or `year` that separates the groups.
    pub by: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub count: usize,
    pub sum: f64,
}

impl Query {
    pub fn matches<'a>(&'a self, store: &'a Store, access: &'a Access) -> impl Iterator<Item = &'a Doc> {
        store.list(access, &self.filter).filter(|d| {
            self.conditions.iter().all(|c| c.accepts(d))
                && self.sum.as_ref().is_none_or(|f| value(d, f).and_then(Json::num).is_some())
        })
    }

    /// One group with an empty name when nothing separates them.
    pub fn groups(&self, store: &Store, access: &Access) -> Vec<Group> {
        let mut groups: BTreeMap<String, (usize, Sum)> = BTreeMap::new();
        if self.by.is_none() {
            groups.insert(String::new(), Default::default());
        }
        for d in self.matches(store, access) {
            let n = self.sum.as_ref().and_then(|f| value(d, f)).and_then(Json::num).unwrap_or(0.0);
            let names = match self.by.as_deref() {
                None => vec![String::new()],
                Some("tag") => d.note.tags.clone(),
                Some("space") => vec![d.note.space.clone()],
                Some("month") => vec![crate::time::date(d.at)[..7].into()],
                Some("year") => vec![crate::time::date(d.at)[..4].into()],
                Some(f) => value(d, f).map(plain).into_iter().collect(),
            };
            for name in names {
                let g = groups.entry(name).or_default();
                g.0 += 1;
                g.1.add(n);
            }
        }
        groups.into_iter().map(|(name, (count, sum))| Group { name, count, sum: sum.total() }).collect()
    }
}

/// Adds in millionths, so that 0.1 + 0.2 is 0.3. Values too large or too
/// precise for that are added as they are.
#[derive(Default)]
struct Sum {
    millionths: i128,
    rest: f64,
}

impl Sum {
    fn add(&mut self, n: f64) {
        let m = (n * 1e6).round();
        if n.abs() < 1e12 && (m / 1e6 - n).abs() <= n.abs() * 1e-15 {
            self.millionths += m as i128;
        } else {
            self.rest += n;
        }
    }
    fn total(&self) -> f64 {
        self.millionths as f64 / 1e6 + self.rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Body, Event, Id, Note, VersionId};

    fn store() -> Store {
        let mut s = Store::default();
        let rows = [(0.1, "food"), (0.2, "food"), (30.0, "fuel"), (7.25, "food")];
        for (i, (amount, category)) in rows.iter().enumerate() {
            let data = vec![("amount".into(), Json::Num(*amount)), ("category".into(), (*category).into())];
            let note = Note { data, tags: vec!["expense".into()], ..Note::default() };
            let i = i as u64;
            let body = Body::Put { id: Id([i as u8; 10]), replaces: vec![], note };
            s.apply(VersionId { device: 1, seq: i }, Event { clock: i, at: i * 86400 * 31, by: "x".into(), body });
        }
        s
    }

    #[test]
    fn adds_counts_and_groups() {
        let (s, me) = (store(), Access::owner());
        let q = |c: &[&str], sum: bool, by: Option<&str>| Query {
            conditions: c.iter().map(|c| Condition::parse(c).unwrap()).collect(),
            sum: sum.then(|| "amount".into()),
            by: by.map(Into::into),
            ..Query::default()
        };
        let g = q(&["category=food", "amount<1"], true, None).groups(&s, &me);
        assert_eq!(g, [Group { name: "".into(), count: 2, sum: 0.3 }]);
        let g = q(&[], true, Some("category")).groups(&s, &me);
        assert_eq!((g[0].name.as_str(), g[0].sum, g[1].sum), ("food", 7.55, 30.0));
        assert_eq!(q(&["amount>=7.25"], false, None).groups(&s, &me)[0].count, 2);
        assert_eq!(q(&["category!=food"], false, None).groups(&s, &me)[0].count, 1);
        assert_eq!(q(&["missing=1"], false, None).groups(&s, &me)[0].count, 0);
        assert_eq!(q(&[], false, Some("month")).groups(&s, &me).len(), 4);
        for bad in ["amount", "=x", "", "a!b"] {
            assert!(Condition::parse(bad).is_err(), "{bad}");
        }
    }
}
