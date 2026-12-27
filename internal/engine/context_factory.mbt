///|
pub struct ActivationPort {
  priv runtime : Engine
  priv instance : Instance
  priv activation : Activation
  priv effects : @lifecycle.EffectScope
  priv nested : Bool
}

///|
pub struct CleanupContext {
  priv context : ActivationPort
}

///|
pub struct ServiceRef[T] {
  priv context : ActivationPort
  priv cleanup : Bool
  priv binding : @service.Binding
  priv key : @service.ServiceKey[T]
  priv access : @service.CallAccess?
}

///|
fn ActivationPort::ensure(self : ActivationPort) -> Unit raise CrystariumError {
  guard self.runtime.scopes.contains(self.instance.scope) &&
    !self.runtime.scopes.is_closing(self.instance.scope) else {
    raise Closed
  }
  guard self.activation.normal_valid && !self.effects.tasks().is_stopping() else {
    raise StaleContext
  }
}

///|
fn CleanupContext::ensure(self : CleanupContext) -> Unit raise CrystariumError {
  guard self.context.activation.cleanup_valid else { raise StaleContext }
}

///|
fn ActivationPort::invocation(self : ActivationPort) -> @event.Invocation {
  @event.Invocation::new((body, on_cancel) => {
    guard self.activation.normal_valid && !self.effects.tasks().is_stopping() else {
      raise @event.DispatchCancelled
    }
    match self.effects.tasks().run(self.runtime.driver, body, on_cancel~) {
      @lifecycle.Succeeded(_) => ()
      @lifecycle.Failed(error) => raise error
      @lifecycle.Cancelled => raise @event.DispatchCancelled
    }
  })
}

///|
fn[T] unwrap_completion(result : @lifecycle.Completion[T]) -> T raise {
  match result {
    @lifecycle.Succeeded(value) => value
    @lifecycle.Failed(error) => raise error
    @lifecycle.Cancelled => raise ExecutionCancelled
  }
}

///|
fn[T] ActivationPort::get_service(
  self : ActivationPort,
  key : @service.ServiceKey[T],
  required : Bool,
  cleanup : Bool,
  access? : @service.CallAccess,
) -> ServiceRef[T]? raise {
  guard self.instance.definition.requires.any(fn(requirement) {
    requirement.key == key.id() && requirement.required == required
  }) else {
    raise ContractViolation(
      "service was not declared with this dependency kind",
    )
  }
  match self.activation.bindings.get(key.id()) {
    Some(binding) => Some({ context: self, cleanup, binding, key, access, })
    None =>
      if required {
        raise ContractViolation("required service is unavailable")
      } else {
        None
      }
  }
}

///|
pub fn[T] ActivationPort::service(
  self : ActivationPort,
  key : @service.ServiceKey[T],
) -> ServiceRef[T] raise {
  self.ensure()
  self.get_service(key, true, false).unwrap()
}

///|
pub fn[T] ActivationPort::optional_service(
  self : ActivationPort,
  key : @service.ServiceKey[T],
) -> ServiceRef[T]? raise {
  self.ensure()
  self.get_service(key, false, false)
}

///|
pub fn[T] ActivationPort::service_layers(
  self : ActivationPort,
  key : @service.ServiceKey[T],
) -> Array[Json] {
  let layers = self.instance.definition.intercepts
    .filter(fn(entry) { entry.0 == key.id() })
    .map(fn(entry) { entry.1 })
  layers.append(
    self.runtime.scopes.interceptions(self.instance.scope, key.id()),
  )
  layers
}

///|
pub fn[T] CleanupContext::service(
  self : CleanupContext,
  key : @service.ServiceKey[T],
) -> ServiceRef[T] raise {
  self.ensure()
  self.context.get_service(key, true, true).unwrap()
}

///|
pub fn[T] CleanupContext::optional_service(
  self : CleanupContext,
  key : @service.ServiceKey[T],
) -> ServiceRef[T]? raise {
  self.ensure()
  self.context.get_service(key, false, true)
}

///|
pub fn[T] CleanupContext::service_layers(
  self : CleanupContext,
  key : @service.ServiceKey[T],
) -> Array[Json] {
  self.context.service_layers(key)
}

///|
pub fn CleanupContext::event_scope(self : CleanupContext) -> @identity.ScopeId {
  self.context.event_scope()
}
