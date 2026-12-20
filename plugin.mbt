///|
pub struct Plugin[C] {
  priv identity : @identity.KeyId
  priv provides : Array[@identity.KeyId]
  priv requires : Array[@dependency.Requirement]
  priv intercepts : Array[(@identity.KeyId, Json)]
  priv validate : (C) -> Unit raise
  priv start : async (Context, C) -> Unit
}

///|
pub fn[C] Plugin::new(
  start : async (Context, C) -> Unit,
  provides~ : Array[@identity.KeyId] = [],
  requires~ : Array[@dependency.Requirement] = [],
  intercepts~ : Array[(@identity.KeyId, Json)] = [],
  validate~ : (C) -> Unit raise = fn(_) { () },
) -> Plugin[C] {
  {
    identity: @identity.KeyId::fresh(),
    provides: provides.copy(),
    requires: requires.copy(),
    intercepts: intercepts.copy(),
    validate,
    start,
  }
}

///|
pub fn[C] Plugin::id(self : Plugin[C]) -> @identity.KeyId {
  self.identity
}

///|
pub fn[C] Plugin::validate(self : Plugin[C], config : C) -> Unit raise {
  ignore(self.bind(config))
}

///|
fn[C] Plugin::bind(self : Plugin[C], config : C) -> @engine.BoundPlugin raise {
  (self.validate)(config) catch {
    error => raise @engine.CrystariumError::InvalidConfig(error)
  }
  let seen : Map[@identity.KeyId, Unit] = Map([])
  for key in self.provides {
    guard !seen.contains(key) else {
      raise @engine.CrystariumError::ContractViolation("duplicate provided key")
    }
    seen[key] = ()
  }
  seen.clear()
  for requirement in self.requires {
    guard !seen.contains(requirement.key) else {
      raise @engine.CrystariumError::ContractViolation(
        "duplicate dependency key",
      )
    }
    seen[requirement.key] = ()
  }
  @engine.BoundPlugin::new(
    self.identity,
    self.provides.copy(),
    self.requires.copy(),
    self.intercepts.copy(),
    port => (self.start)(Context::{ inner: port, }, config),
  )
}
