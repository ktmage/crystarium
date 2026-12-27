///|
pub struct Runtime {
  priv inner : @engine.Engine
}

///|
pub fn Runtime::new(driver : @lifecycle.Driver) -> Runtime {
  { inner: @engine.Engine::new(driver), }
}

///|
pub fn Runtime::id(self : Runtime) -> @identity.RuntimeId {
  self.inner.id()
}

///|
pub fn Runtime::root(self : Runtime) -> Scope {
  { inner: self.inner.root(), }
}

///|
pub fn Runtime::close(self : Runtime) -> @engine.Operation {
  self.inner.close()
}

///|
pub fn Runtime::observe_operation(
  self : Runtime,
  operation : @engine.Operation,
) -> @engine.Operation raise {
  self.inner.observe_operation(operation)
}

///|
pub fn Runtime::observe(
  self : Runtime,
  callback : (@engine.StateChange) -> Unit raise,
) -> @engine.Observation {
  self.inner.observe(callback)
}

///|
pub fn Runtime::observation_errors(self : Runtime) -> Array[Error] {
  self.inner.observation_errors()
}
