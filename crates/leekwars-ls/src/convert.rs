//! LeekScript values ↔ the catalogue's typed arguments and results (fight functions §2.1).

use std::rc::Rc;

use leekscript_runtime::value::{Map, Set};
use leekscript_runtime::{Ctx, RuntimeError, Value, convert};
use leekwars_controller::api::{EffectView, TemplateView};
use leekwars_controller::catalogue::ValueType;

/// An optional integer argument after conversion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opt {
    /// Not passed.
    Absent,
    /// `null`.
    Null,
    /// A number (narrowed to 32 bits).
    Int(i32),
    /// Anything else (the call answers its default).
    Bad,
}

impl Opt {
    /// `None` for absent or null (self / the held item), the id otherwise.
    pub fn or_self(self) -> Option<Option<i32>> {
        match self {
            Opt::Absent | Opt::Null => Some(None),
            Opt::Int(i) => Some(Some(i)),
            Opt::Bad => None,
        }
    }
}

/// The arguments of one call.
pub struct Args<'a>(pub &'a [Value]);

impl Args<'_> {
    /// Number of arguments passed.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Argument `i` (`null` when absent).
    pub fn get(&self, i: usize) -> Value {
        self.0.get(i).cloned().unwrap_or_default()
    }

    /// Whether argument `i` was passed.
    pub fn has(&self, i: usize) -> bool {
        i < self.0.len()
    }

    /// An `integer` parameter: null → 0, the language's integer conversion, low 32 bits.
    pub fn int(&self, ctx: &mut Ctx, i: usize) -> Result<i32, RuntimeError> {
        Ok(self.long(ctx, i)? as i32)
    }

    /// An `integer` parameter, 64 bits.
    pub fn long(&self, ctx: &mut Ctx, i: usize) -> Result<i64, RuntimeError> {
        match self.0.get(i) {
            None | Some(Value::Null) => Ok(0),
            Some(v) => convert::longint(ctx, v),
        }
    }

    /// An `integer?` parameter.
    pub fn opt(&self, i: usize) -> Opt {
        match self.0.get(i) {
            None => Opt::Absent,
            Some(Value::Null) => Opt::Null,
            Some(Value::Int(n)) => Opt::Int(*n as i32),
            Some(Value::Real(r)) => Opt::Int(convert::trunc(*r) as i32),
            Some(Value::Big(b)) => Opt::Int(convert::big_low64(&b.value) as i32),
            Some(_) => Opt::Bad,
        }
    }

    /// An array argument's elements (`None` when not an array).
    pub fn list(&self, i: usize) -> Option<Vec<Value>> {
        list_of(self.0.get(i)?)
    }

    /// An array argument converted to integers (`None` when not an array).
    pub fn ints(&self, ctx: &mut Ctx, i: usize) -> Result<Option<Vec<i32>>, RuntimeError> {
        let Some(items) = self.list(i) else {
            return Ok(None);
        };
        let mut out = Vec::with_capacity(items.len());
        for v in &items {
            out.push(convert::longint(ctx, v)? as i32);
        }
        Ok(Some(out))
    }
}

/// The elements of an array value (dense or legacy).
pub fn list_of(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Array(a) => Some(a.to_vec()),
        Value::Legacy(a) => Some(a.values()),
        _ => None,
    }
}

/// An integer or null.
pub fn int_or_null(v: Option<i64>) -> Value {
    v.map_or(Value::Null, Value::Int)
}

/// An array of the AI's family. In versions 1–3 a legacy array built element by element,
/// each creation charged `C(1)` + `U(2 + ⌊⌊√size⌋ / 3⌋)` (operations §3.7).
pub fn array(ctx: &mut Ctx, items: Vec<Value>) -> Result<Value, RuntimeError> {
    if ctx.v(4) {
        return leekscript_vm::array(ctx, items);
    }
    let a = leekscript_runtime::LegacyArray::new(&ctx.ram)?;
    for (i, v) in items.into_iter().enumerate() {
        a.push_raw(v)?;
        ctx.charge(1)?;
        let size = (i + 1) as f64;
        ctx.charge_unchecked(2 + (size.sqrt().floor() as i64) / 3);
    }
    Ok(Value::Legacy(a))
}

/// An array of integers.
pub fn ints(ctx: &mut Ctx, items: impl IntoIterator<Item = i64>) -> Result<Value, RuntimeError> {
    array(ctx, items.into_iter().map(Value::Int).collect())
}

/// A v4 map whatever the version, each insertion charged `U(3)` (operations §3.5).
pub fn map_v4(ctx: &mut Ctx, entries: Vec<(Value, Value)>) -> Result<Value, RuntimeError> {
    ctx.charge_unchecked(3 * entries.len() as i64);
    Ok(Value::Map(Map::from_entries(&ctx.ram, entries)?))
}

/// The value a call answers when an argument fails its conversion: the default of the
/// overload's result type.
pub fn default_of(ctx: &mut Ctx, t: ValueType) -> Result<Value, RuntimeError> {
    use ValueType as T;
    Ok(match t {
        T::Int => Value::Int(0),
        T::Real => Value::Real(0.0),
        T::Bool => Value::Bool(false),
        T::Str => Value::from(""),
        T::ArrayInt | T::Array | T::ArrayOfArrays | T::Templates | T::Effects => {
            array(ctx, Vec::new())?
        }
        T::SetInt => int_set(ctx, [])?,
        T::Map | T::MapIntInt | T::MapStrStr | T::MapIntStr => map_v4(ctx, Vec::new())?,
        _ => Value::Null,
    })
}

/// A v4 array whatever the version.
pub fn array_v4(ctx: &Ctx, items: Vec<Value>) -> Result<Value, RuntimeError> {
    leekscript_vm::array_v4(ctx, items)
}

/// A set of integers.
pub fn int_set(ctx: &Ctx, items: impl IntoIterator<Item = i64>) -> Result<Value, RuntimeError> {
    let s: Rc<Set> = Set::new(&ctx.ram)?;
    for i in items {
        s.insert(Value::Int(i))?;
    }
    Ok(Value::Set(s))
}

/// `getEffects` arrays.
pub fn effects(ctx: &mut Ctx, list: &[EffectView]) -> Result<Value, RuntimeError> {
    let mut out = Vec::with_capacity(list.len());
    for e in list {
        out.push(array(
            ctx,
            vec![
                Value::Int(e.kind),
                Value::Int(i64::from(e.value)),
                Value::Int(i64::from(e.caster)),
                Value::Int(i64::from(e.turns)),
                Value::Bool(e.critical),
                Value::Int(i64::from(e.item)),
                Value::Int(i64::from(e.target)),
                Value::Int(e.modifiers),
            ],
        )?);
    }
    array(ctx, out)
}

/// Effect-template arrays.
pub fn templates(ctx: &mut Ctx, list: &[TemplateView]) -> Result<Value, RuntimeError> {
    let mut out = Vec::with_capacity(list.len());
    for t in list {
        out.push(array(
            ctx,
            vec![
                Value::Int(t.kind),
                Value::Real(t.min),
                Value::Real(t.max),
                Value::Int(i64::from(t.turns)),
                Value::Int(t.targets),
                Value::Int(t.modifiers),
            ],
        )?);
    }
    array(ctx, out)
}

/// What copying a team-message payload costs (charged when it is sent and again when it is
/// read). Oracle: arrays and sets `1 + n`, maps `1 + 4n`, objects `2n`, plus their contents.
pub fn message_copy_cost(v: &Value) -> i64 {
    fn walk(v: &Value, depth: u32) -> i64 {
        if depth > 64 {
            return 0;
        }
        let inner = |items: Vec<Value>| -> i64 { items.iter().map(|x| walk(x, depth + 1)).sum() };
        match v {
            Value::Array(a) => 1 + a.len() as i64 + inner(a.to_vec()),
            Value::Legacy(a) => 1 + a.len() as i64 + inner(a.values()),
            Value::Set(s) => 1 + s.len() as i64 + inner(s.values()),
            Value::Map(m) => 1 + 4 * m.len() as i64 + inner(m.values()),
            Value::Object(o) => {
                2 * o.len() as i64 + inner(o.fields().into_iter().map(|(_, f)| f.value).collect())
            }
            _ => 0,
        }
    }
    walk(v, 0)
}
