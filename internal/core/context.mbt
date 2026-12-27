///|
pub struct Context {
  priv inner : @engine.ActivationPort
}

///|
pub fn[T] Context::provide(
  self : Context,
  key : @service.ServiceKey[T],
  value : T,
) -> Unit raise {
  self.inner.provide(key, value)
}

///|
pub fn Context::effect(
  self : Context,
  dispose : async (@engine.CleanupContext) -> Unit,
) -> @lifecycle.EffectHandle raise {
  self.inner.effect(dispose)
}

///|
pub fn Context::instance_id(self : Context) -> @identity.InstanceId {
  self.inner.instance_id()
}

///|
pub fn Context::activation_id(self : Context) -> @identity.ActivationId {
  self.inner.activation_id()
}

pub fn Context::observe_operation(
  self : Context,
  operation : @engine.Operation,
) -> @engine.Operation raise {
  self.inner.observe_operation(operation)
}

///|
pub fn Context::event_scope(self : Context) -> @identity.ScopeId {
  self.inner.event_scope()
}

///|
pub fn Context::spawn(
  self : Context,
  body : async () -> Unit,
) -> @lifecycle.TaskHandle raise {
  self.inner.spawn(body)
}

///|
pub async fn[T] Context::acquire(
  self : Context,
  acquire : async () -> T,
  release : async (T) -> Unit,
) -> T {
  self.inner.acquire(acquire, release)
}

///|
pub fn Context::child_scope(self : Context) -> Scope raise {
  { inner: self.inner.child_scope(), }
}

///|
pub fn[I, O] Context::on_emit(
  self : Context,
  key : @event.EmitKey[I, O],
  callback : (I) -> O raise,
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.inner.on_emit(key, callback, priority~)
}

///|
pub fn[I, O] Context::on_bail(
  self : Context,
  key : @event.BailKey[I, O],
  callback : (I) -> @event.Decision[O] raise,
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.inner.on_bail(key, callback, priority~)
}

///|
pub fn[I, O] Context::on_parallel(
  self : Context,
  key : @event.ParallelKey[I, O],
  callback : async (I) -> O,
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.inner.on_parallel(key, callback, priority~)
}

///|
pub fn[I, O] Context::on_serial(
  self : Context,
  key : @event.SerialKey[I, O],
  callback : async (I) -> @event.Decision[O],
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.inner.on_serial(key, callback, priority~)
}

///|
pub fn[I, O] Context::on_waterfall(
  self : Context,
  key : @event.WaterfallKey[I, O],
  callback : async (I, async (I) -> O) -> O,
  priority~ : Int32 = 0,
) -> @event.Subscription raise {
  self.inner.on_waterfall(key, callback, priority~)
}

///|
pub fn[I, O] Context::emit(
  self : Context,
  key : @event.EmitKey[I, O],
  input : I,
) -> Array[@event.Outcome[O]] raise {
  self.inner.emit(key, input)
}

///|
pub fn[I, O] Context::bail(
  self : Context,
  key : @event.BailKey[I, O],
  input : I,
) -> @event.Decision[O] raise {
  self.inner.bail(key, input)
}

///|
pub async fn[I, O] Context::parallel(
  self : Context,
  key : @event.ParallelKey[I, O],
  input : I,
) -> Array[@event.Outcome[O]] {
  self.inner.parallel(key, input)
}

///|
pub async fn[I, O] Context::serial(
  self : Context,
  key : @event.SerialKey[I, O],
  input : I,
) -> @event.Decision[O] {
  self.inner.serial(key, input)
}

///|
pub async fn[I, O] Context::waterfall(
  self : Context,
  key : @event.WaterfallKey[I, O],
  input : I,
  terminal : async (I) -> O,
) -> O {
  self.inner.waterfall(key, input, terminal)
}

///|
pub fn[T] Context::service(
  self : Context,
  key : @service.ServiceKey[T],
) -> @engine.ServiceRef[T] raise {
  self.inner.service(key)
}

///|
pub fn[T] Context::optional_service(
  self : Context,
  key : @service.ServiceKey[T],
) -> @engine.ServiceRef[T]? raise {
  self.inner.optional_service(key)
}

///|
pub fn[T] Context::service_layers(
  self : Context,
  key : @service.ServiceKey[T],
) -> Array[Json] {
  self.inner.service_layers(key)
}

///|
pub fn[T] Context::provide_with(
  self : Context,
  key : @service.ServiceKey[T],
  factory : (@engine.ServiceContext) -> T raise,
) -> Unit raise {
  self.inner.provide_with(key, factory)
}

///|
pub async fn[T] Context::with_effect(
  self : Context,
  body : async (Context) -> T,
) -> (T, @lifecycle.EffectHandle) {
  self.inner.with_effect(port => body({ inner: port, }))
}

///|
pub fn[C] Context::install(
  self : Context,
  plugin : Plugin[C],
  config : C,
) -> (Handle, @engine.Operation) raise {
  let (handle, operation) = self.inner.install(plugin.inner, config)
  ({ inner: handle, }, operation)
}

///|
pub fn[T] Context::publish(
  self : Context,
  key : @service.ServiceKey[T],
  value : T,
) -> (Handle, @engine.Operation) raise {
  let (handle, operation) = self.inner.publish(key, value)
  ({ inner: handle, }, operation)
}
