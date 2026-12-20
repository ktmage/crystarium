///|
pub struct Scope {
  priv inner : @engine.Scope
}

///|
pub fn Scope::id(self : Scope) -> @identity.ScopeId {
  self.inner.id()
}

///|
pub fn Scope::child(self : Scope) -> Scope raise {
  { inner: self.inner.child(), }
}

///|
pub fn Scope::close(self : Scope) -> @engine.Operation {
  self.inner.close()
}

///|
pub fn[C] Scope::install(
  self : Scope,
  plugin : Plugin[C],
  config : C,
) -> (Handle, @engine.Operation) raise {
  let (handle, operation) = self.inner.install_bound(plugin.bind(config))
  ({ inner: handle, }, operation)
}

///|
pub fn[T] Scope::isolate(
  self : Scope,
  realm : @service.ServiceRealm[T],
) -> Scope raise {
  { inner: self.inner.isolate(realm), }
}

///|
pub fn[T] Scope::intercept(
  self : Scope,
  key : @service.ServiceKey[T],
  metadata : Json,
) -> Scope raise {
  { inner: self.inner.intercept(key, metadata), }
}

///|
pub fn Scope::isolate_events(self : Scope) -> Scope raise {
  { inner: self.inner.isolate_events(), }
}

///|
pub fn Scope::shadow(self : Scope) -> Scope raise {
  { inner: self.inner.shadow(), }
}
