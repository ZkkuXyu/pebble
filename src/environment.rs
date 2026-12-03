use crate::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type Env = Rc<RefCell<Scope>>;

pub struct Scope {
    vars: HashMap<String, Value>,
    parent: Option<Env>,
}

pub fn new_global() -> Env {
    Rc::new(RefCell::new(Scope {
        vars: HashMap::new(),
        parent: None,
    }))
}

pub fn child(parent: &Env) -> Env {
    Rc::new(RefCell::new(Scope {
        vars: HashMap::new(),
        parent: Some(Rc::clone(parent)),
    }))
}

pub fn define(env: &Env, name: &str, value: Value) {
    env.borrow_mut().vars.insert(name.to_string(), value);
}

pub fn get(env: &Env, name: &str) -> Result<Value, String> {
    if let Some(v) = env.borrow().vars.get(name) {
        return Ok(v.clone());
    }
    match &env.borrow().parent {
        Some(parent) => get(parent, name),
        None => Err(format!("undefined variable '{name}'")),
    }
}

pub fn assign(env: &Env, name: &str, value: Value) -> Result<(), String> {
    if env.borrow().vars.contains_key(name) {
        env.borrow_mut().vars.insert(name.to_string(), value);
        return Ok(());
    }
    let parent = env.borrow().parent.clone();
    match parent {
        Some(parent) => assign(&parent, name, value),
        None => Err(format!("undefined variable '{name}'")),
    }
}
