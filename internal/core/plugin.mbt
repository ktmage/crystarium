///|
pub struct Plugin[C] {
  priv inner : @engine.Plugin[C]
}

///|
pub fn[C] Plugin::new(
  start : async (Context, C) -> Unit,
  definition~ : String = "",
  provides~ : Array[@identity.KeyId] = [],
  requires~ : Array[@dependency.Requirement] = [],
  intercepts~ : Array[(@identity.KeyId, Json)] = [],
  validate~ : (C) -> Unit raise = fn(_) { () },
) -> Plugin[C] {
  {
    inner: @engine.Plugin::new(
      (port, config) => start(Context::{ inner: port, }, config),
      definition~,
      provides~,
      requires~,
      intercepts~,
      validate~,
    ),
  }
}

///|
pub fn[C] Plugin::id(self : Plugin[C]) -> @identity.KeyId {
  self.inner.id()
}

///|
pub fn[C] Plugin::validate(self : Plugin[C], config : C) -> Unit raise {
  self.inner.validate(config)
}
