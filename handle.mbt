///|
pub struct Handle {
  priv inner : @engine.Handle
}

///|
pub fn Handle::id(self : Handle) -> @identity.InstanceId {
  self.inner.id()
}

///|
pub fn[C] Handle::update(
  self : Handle,
  plugin : Plugin[C],
  config : C,
) -> @engine.Operation raise {
  self.inner.update_bound(plugin.bind(config))
}

///|
pub fn[C] Handle::replace(
  self : Handle,
  plugin : Plugin[C],
  config : C,
) -> @engine.Operation raise {
  self.inner.replace_bound(plugin.bind(config))
}

///|
pub fn Handle::retry(self : Handle) -> @engine.Operation raise {
  self.inner.retry()
}

///|
pub fn Handle::retry_stop(self : Handle) -> @engine.Operation {
  self.inner.retry_stop()
}

///|
pub fn Handle::remove(self : Handle) -> @engine.Operation {
  self.inner.remove()
}

///|
pub fn Handle::snapshot(self : Handle) -> @engine.Snapshot {
  self.inner.snapshot()
}
