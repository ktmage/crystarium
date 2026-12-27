///|
#derive(Debug)
pub(all) suberror EffectFailed {
  EffectFailed(Error, Error)
}

///|
pub extend EffectFailed with Debug::{to_repr}

///|
pub async fn[T] ActivationPort::with_effect(
  self : ActivationPort,
  body : async (ActivationPort) -> T,
) -> (T, @lifecycle.EffectHandle) {
  self.ensure()
  let (effects, handle) = self.effects.child()
  let context : ActivationPort = { ..self, effects, nested: true, }
  let result = effects.tasks().run(self.runtime.driver, () => body(context))
  let value = match result {
    @lifecycle.Succeeded(value) => value
    _ => {
      let cause = match result {
        @lifecycle.Failed(error) => error
        _ => ExecutionCancelled
      }
      handle.dispose() catch {
        cleanup => raise EffectFailed(cause, cleanup)
      }
      raise cause
    }
  }
  (value, handle)
}

///|
pub fn ActivationPort::event_scope(self : ActivationPort) -> @identity.ScopeId {
  self.runtime.scopes.event_scope(self.instance.scope)
}

///|
fn ActivationPort::own_subscription(
  self : ActivationPort,
  subscription : @event.Subscription,
) -> @event.Subscription raise {
  let effect = self.effects.add(() => subscription.remove(), stop=() => {
    subscription.remove()
  })
  @event.Subscription::new(fn() {
    subscription.remove()
    effect.unregister() catch {
      _ => ()
    }
  })
}

///|
pub fn[C] ActivationPort::install(
  self : ActivationPort,
  plugin : Plugin[C],
  config : C,
) -> (Handle, Operation) raise {
  self.ensure()
  let definition = plugin.bind(config)
  let (scope, cleanup) = self.owned_scope()
  // A synchronous rejection precedes commit; no one else owns this scope.
  errdefer {
    self.runtime.scopes.forget(scope.id)
    try! cleanup.unregister()
  }
  scope.install_bound(definition)
}

///|
pub fn[T] ActivationPort::publish(
  self : ActivationPort,
  key : @service.ServiceKey[T],
  value : T,
) -> (Handle, Operation) raise {
  self.install(
    Plugin::new((ctx, _) => ctx.provide(key, value), provides=[key.id()]),
    (),
  )
}
