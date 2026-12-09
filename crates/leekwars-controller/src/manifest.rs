//! The catalogue as a `leekscript-host` manifest: what a LeekScript compiler needs to resolve,
//! type and cost the fight functions and constants.

use leekscript_host::{ConstValue, FnId, HostConstant, HostFunction, HostManifest, HostType};

use crate::catalogue::{CONSTANTS, ConstantValue, FUNCTIONS, FunctionInfo, ValueType};

/// Name of the exported manifest.
pub const MANIFEST_NAME: &str = "leekwars-fight";

/// The host type of a catalogue type.
pub fn host_type(t: ValueType) -> HostType {
    use ValueType as T;
    let int_array = || HostType::array(HostType::Int);
    let number = HostType::Union(vec![HostType::Int, HostType::Real]);
    match t {
        T::Any => HostType::Any,
        T::Void => HostType::Void,
        T::Null => HostType::Null,
        T::Int => HostType::Int,
        T::IntOrNull => HostType::Int.nullable(),
        T::Real => HostType::Real,
        T::Bool => HostType::Bool,
        T::BoolOrNull => HostType::Bool.nullable(),
        T::Str => HostType::String,
        T::StrOrNull => HostType::String.nullable(),
        T::Function => HostType::Function,
        T::Array => HostType::array(HostType::Any),
        T::ArrayOrNull => HostType::array(HostType::Any).nullable(),
        T::ArrayInt => int_array(),
        T::ArrayIntOrNull => int_array().nullable(),
        T::IntOrArrayInt => HostType::Union(vec![int_array(), HostType::Int]),
        T::IntOrArrayIntOrNull => HostType::Union(vec![int_array(), HostType::Int, HostType::Null]),
        T::Map => HostType::map(HostType::Any, HostType::Any),
        T::MapIntInt => HostType::map(HostType::Int, HostType::Int),
        T::MapIntIntOrNull => HostType::map(HostType::Int, HostType::Int).nullable(),
        T::MapStrStr => HostType::map(HostType::String, HostType::String),
        T::MapIntStr => HostType::map(HostType::Int, HostType::String),
        // Sets have no host type: the analysis sees them as any.
        T::SetInt | T::SetIntOrNull => HostType::Any,
        T::ArrayOfArrays => HostType::array(HostType::array(HostType::Any)),
        T::Templates => HostType::array(HostType::array(number)),
        T::TemplatesOrNull => HostType::array(HostType::array(number)).nullable(),
        T::Effects => HostType::array(HostType::array(HostType::Any)),
        T::EffectsOrNull => HostType::array(HostType::array(HostType::Any)).nullable(),
    }
}

/// The union of some host types (duplicates dropped, a single member unwrapped).
fn union(types: impl IntoIterator<Item = HostType>) -> HostType {
    let mut members: Vec<HostType> = Vec::new();
    for t in types {
        let parts = match t {
            HostType::Union(v) => v,
            other => vec![other],
        };
        for p in parts {
            if p == HostType::Any {
                return HostType::Any;
            }
            if !members.contains(&p) {
                members.push(p);
            }
        }
    }
    match members.len() {
        0 => HostType::Any,
        1 => members.remove(0),
        _ => HostType::Union(members),
    }
}

/// The manifest entry of one catalogue function: the parameters of its longest overload, each
/// typed with the union of what the overloads accept at that position, the smallest arity as
/// the required count and the union of the results.
pub fn host_function(info: &FunctionInfo) -> HostFunction {
    let max = info.max_args();
    let longest = info
        .signatures
        .iter()
        .find(|s| s.params.len() == max)
        .map_or(&[][..], |s| s.params);
    let mut f = HostFunction::new(
        FnId(u32::from(u16::from(info.function))),
        info.name,
        union(info.signatures.iter().map(|s| host_type(s.ret))),
    )
    .cost(info.cost)
    .versions(leekscript_host::MIN_VERSION, info.max_version);
    for (i, _) in longest.iter().enumerate() {
        let ty = union(
            info.signatures
                .iter()
                .filter_map(|s| s.params.get(i))
                .map(|&t| host_type(t)),
        );
        f = f.param(param_name(info, i), ty);
    }
    if info.min_args() < max {
        f = f.optional_from(info.min_args());
    }
    f.deprecated = info.deprecated;
    f.file_argument = info.file_argument;
    if let Some(r) = info.replacement {
        f = f.replaced_by(r);
    }
    f
}

fn param_name(info: &FunctionInfo, i: usize) -> String {
    let _ = info;
    format!("arg{i}")
}

/// Every fight function and constant as a host manifest.
pub fn manifest() -> HostManifest {
    let mut m = HostManifest::new(MANIFEST_NAME, env!("CARGO_PKG_VERSION"));
    m.functions = FUNCTIONS.iter().map(host_function).collect();
    m.constants = CONSTANTS
        .iter()
        .map(|c| {
            HostConstant::new(
                c.name,
                match c.value {
                    ConstantValue::Int(i) => ConstValue::Int(i),
                    ConstantValue::Real(r) => ConstValue::Real(r),
                },
            )
        })
        .collect();
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_valid() {
        let m = manifest();
        assert_eq!(m.validate(), Ok(()));
        assert_eq!(m.functions.len(), 214);
        let f = m
            .functions
            .iter()
            .find(|f| f.name == "getCellToUseWeapon")
            .unwrap();
        assert_eq!((f.min(), f.max(), f.cost), (1, 3, 38_080));
        let g = m.functions.iter().find(|f| f.name == "getLeek").unwrap();
        assert!(g.available_in(3) && !g.available_in(4));
    }
}
