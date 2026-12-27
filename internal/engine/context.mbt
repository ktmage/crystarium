///|
pub fn[T] ActivationPort::provide(
  self : ActivationPort,
  key : @service.ServiceKey[T],
  value : T,
) -> Unit raise {
  self.ensure_provision(key.id())
  self.runtime.services.stage(
    key,
    {
      runtime: self.runtime.id,
      scope: self.instance.scope,
      instance: self.instance.id,
      activation: self.activation.id,
    },
    value,
  )
}

///|
pub fn ActivationPort::effect(
  self : ActivationPort,
  dispose : async (CleanupContext) -> Unit,
) -> @lifecycle.EffectHandle raise {
  self.ensure()
  self.effects.add(() => dispose({ context: self, }))
}

///|
pub fn ActivationPort::instance_id(self : ActivationPort) -> @identity.InstanceId {
  self.instance.id
}

///|
pub fn ActivationPort::activation_id(
  self : ActivationPort,
) -> @identity.ActivationId {
  self.activation.id
}

///|
pub fn ActivationPort::observe_operation(
  self : ActivationPort,
  operation : Operation,
) -> Operation raise {
  self.ensure()
  self.runtime.observe_operation(operation)
}

///|
pub fn ActivationPort::spawn(
  self : ActivationPort,
  body : async () -> Unit,
) -> @lifecycle.TaskHandle raise {
  self.ensure()
  self.effects
  .tasks()
  .spawn(
    self.runtime.driver,
    body,
    is_cancellation=fn(error) {
      error is ExecutionCancelled ||
      error is @lifecycle.AcquisitionCancelled ||
      error is @event.DispatchCancelled
    },
    completed=fn(result) {
      if result is @lifecycle.Failed(error) {
        self.runtime.commit(fn() {
          if self.activation.normal_valid {
            self.runtime.fail_instance(
              self.instance,
              self.activation,
              Run,
              error,
            )
          }
        })
      }
    },
  )
}

///|
pub async fn[T] ActivationPort::acquire(
  self : ActivationPort,
  acquire : async () -> T,
  release : async (T) -> Unit,
) -> T {
  self.ensure()
  self.effects.acquire(self.runtime.driver, acquire, release)
}

///|
pub fn ActivationPort::child_scope(self : ActivationPort) -> Scope raise {
  self.owned_scope().0
}

///|
fn ActivationPort::owned_scope(
  self : ActivationPort,
) -> (Scope, @lifecycle.EffectHandle) raise {
  self.ensure()
  let id = self.runtime.scopes.add(self.instance.scope, owner={
    instance: self.instance.id,
    activation: self.activation.id,
  })
  let scope : Scope = { runtime: self.runtime, id, managed: true, }
  let cleanup = self.effects.add(() => {
    // The runtime stops owned instances before activation cleanup, so only early disposal closes them here.
    if self.activation.normal_valid {
      match self.runtime.observe_operation(scope.close()).wait() {
        Succeeded(_) => ()
        Cancelled(_, _) if !self.activation.normal_valid => ()
        _ => raise StopFailed
      }
    }
  })
  (scope, cleanup)
}

///|
pub fn[I, O] ActivationPort::on_emit(
  self : ActivationPort,
  key : @event.EmitKey[I, O],
  callback : (I) -> O raise,
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.ensure()
  self.own_subscription(
    self.runtime.events.on_emit(
      key,
      self.event_scope(),
      self.activation.id,
      input => {
        callback(input) catch {
          error =>
            raise self.event_failure(key.id(), error, preserve_cancel=false)
        }
      },
      priority~,
    ),
  )
}

///|
pub fn[I, O] ActivationPort::on_bail(
  self : ActivationPort,
  key : @event.BailKey[I, O],
  callback : (I) -> @event.Decision[O] raise,
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.ensure()
  self.own_subscription(
    self.runtime.events.on_bail(
      key,
      self.event_scope(),
      self.activation.id,
      input => {
        callback(input) catch {
          error =>
            raise self.event_failure(key.id(), error, preserve_cancel=false)
        }
      },
      priority~,
    ),
  )
}

///|
pub fn[I, O] ActivationPort::on_parallel(
  self : ActivationPort,
  key : @event.ParallelKey[I, O],
  callback : async (I) -> O,
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.ensure()
  self.own_subscription(
    self.runtime.events.on_parallel(
      key,
      self.event_scope(),
      self.activation.id,
      self.invocation(),
      input => {
        callback(input) catch {
          error => raise self.event_failure(key.id(), error)
        }
      },
      priority~,
    ),
  )
}

///|
pub fn[I, O] ActivationPort::on_serial(
  self : ActivationPort,
  key : @event.SerialKey[I, O],
  callback : async (I) -> @event.Decision[O],
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.ensure()
  self.own_subscription(
    self.runtime.events.on_serial(
      key,
      self.event_scope(),
      self.activation.id,
      self.invocation(),
      input => {
        callback(input) catch {
          error => raise self.event_failure(key.id(), error)
        }
      },
      priority~,
    ),
  )
}

///|
pub fn[I, O] ActivationPort::on_waterfall(
  self : ActivationPort,
  key : @event.WaterfallKey[I, O],
  callback : async (I, async (I) -> O) -> O,
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.ensure()
  self.own_subscription(
    self.runtime.events.on_waterfall(
      key,
      self.event_scope(),
      self.activation.id,
      self.invocation(),
      (input, next) => {
        callback(input, next) catch {
          error => raise self.event_failure(key.id(), error)
        }
      },
      map_error=fn(error) { self.event_failure(key.id(), error) },
      priority~,
    ),
  )
}

///|
pub fn[I, O] ActivationPort::emit(
  self : ActivationPort,
  key : @event.EmitKey[I, O],
  input : I,
) -> Array[@event.Outcome[O]] raise {
  self.ensure()
  key.emit(self.runtime.events, self.event_scope(), input)
}

///|
pub fn[I, O] ActivationPort::bail(
  self : ActivationPort,
  key : @event.BailKey[I, O],
  input : I,
) -> @event.Decision[O] raise {
  self.ensure()
  key.bail(self.runtime.events, self.event_scope(), input)
}

///|
pub async fn[I, O] ActivationPort::parallel(
  self : ActivationPort,
  key : @event.ParallelKey[I, O],
  input : I,
) -> Array[@event.Outcome[O]] {
  self.ensure()
  let dispatch = key.prepare(self.runtime.events, self.event_scope(), input)
  unwrap_completion(self.effects.tasks().run(self.runtime.driver, dispatch))
}

///|
pub async fn[I, O] ActivationPort::serial(
  self : ActivationPort,
  key : @event.SerialKey[I, O],
  input : I,
) -> @event.Decision[O] {
  self.ensure()
  let dispatch = key.prepare(self.runtime.events, self.event_scope(), input)
  unwrap_completion(self.effects.tasks().run(self.runtime.driver, dispatch))
}

///|
pub async fn[I, O] ActivationPort::waterfall(
  self : ActivationPort,
  key : @event.WaterfallKey[I, O],
  input : I,
  terminal : async (I) -> O,
) -> O {
  self.ensure()
  let dispatch = key.prepare(self.runtime.events, self.event_scope(), input, value => {
    terminal(value) catch {
      error => raise self.event_failure(key.id(), error)
    }
  })
  unwrap_completion(self.effects.tasks().run(self.runtime.driver, dispatch))
}

///|
fn ActivationPort::event_failure(
  self : ActivationPort,
  key : @identity.KeyId,
  cause : Error,
  preserve_cancel~ : Bool = true,
) -> Error {
  match cause {
    DispatchFailed(_) => cause
    @event.DispatchCancelled if preserve_cancel => cause
    _ =>
      DispatchFailed({
        runtime: self.runtime.id,
        scope: self.instance.scope,
        instance: self.instance.id,
        activation: self.activation.id,
        key,
        cause,
      })
  }
}

///|
fn ActivationPort::ensure_provision(
  self : ActivationPort,
  key : @identity.KeyId,
) -> Unit raise {
  self.ensure()
  guard !self.nested else {
    raise ContractViolation(
      "use ActivationPort.publish for services owned by a nested effect",
    )
  }
  guard self.instance.state == Starting else {
    raise ContractViolation("provide is only valid during start")
  }
  guard self.instance.definition.provides.contains(key) else {
    raise ContractViolation("provided service was not declared")
  }
}
