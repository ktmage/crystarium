let runtimes : Map[Int, @core.Runtime] = Map([])
let scopes : Map[Int, @core.Scope] = Map([])
let registrations : Map[Int, @core.Handle] = Map([])
let operations : Map[Int, @core.Operation] = Map([])
let loaders : Map[Int, @loader.Loader] = Map([])
let event_subscriptions : Map[UInt64, EventSubscription] = Map([])
let next_event_subscription : Ref[UInt64] = Ref(1UL)
let next_event_sequence : Ref[UInt64] = Ref(1UL)
let waterfall_continuations : Map[UInt64, WaterfallContinuation] = Map([])
let next_waterfall_chain : Ref[UInt64] = Ref(1UL)
let next_waterfall_continuation : Ref[UInt64] = Ref(1UL)
let active_contexts : Map[UInt64, @core.Context] = Map([])
let cleanup_contexts : Map[UInt64, @engine.CleanupContext] = Map([])
let definition_live : Map[UInt64, String] = Map([])
let definition_use_counts : Map[String, Int] = Map([])

let next_rep : Ref[Int] = Ref(1)
let next_wit_id : Ref[UInt64] = Ref(1UL)

let runtime_ids : Map[@core.RuntimeId, UInt64] = Map([])
let scope_ids : Map[@core.ScopeId, UInt64] = Map([])
let instance_ids : Map[@core.InstanceId, UInt64] = Map([])
let activation_ids : Map[@core.ActivationId, UInt64] = Map([])
let operation_ids : Map[@core.OperationId, UInt64] = Map([])
let registration_ids : Map[@core.RegistrationId, UInt64] = Map([])

let keeper_cond : @async-core.CondVar = @async-core.CondVar::CondVar()

let next_context_token : Ref[UInt64] = Ref(1UL)
let pending_contexts : Map[UInt64, @core.Context] = Map([])

pub fn allocate_context_token() -> UInt64 {
  let token = next_context_token.val
  next_context_token.val += 1UL
  token
}

pub fn pending_context(token : UInt64) -> @core.Context? {
  pending_contexts.get(token)
}

fn allocate_rep() -> Int {
  let rep = next_rep.val
  next_rep.val += 1
  rep
}

fn allocate_wit_id() -> UInt64 {
  let id = next_wit_id.val
  next_wit_id.val += 1UL
  id
}

fn map_runtime_id(id : @core.RuntimeId) -> UInt64 {
  match runtime_ids.get(id) {
    Some(value) => value
    None => {
      let value = allocate_wit_id()
      runtime_ids.set(id, value)
      value
    }
  }
}

fn map_scope_id(id : @core.ScopeId) -> UInt64 {
  match scope_ids.get(id) {
    Some(value) => value
    None => {
      let value = allocate_wit_id()
      scope_ids.set(id, value)
      value
    }
  }
}

fn map_instance_id(id : @core.InstanceId) -> UInt64 {
  match instance_ids.get(id) {
    Some(value) => value
    None => {
      let value = allocate_wit_id()
      instance_ids.set(id, value)
      value
    }
  }
}

fn map_activation_id(id : @core.ActivationId) -> UInt64? {
  activation_ids.get(id)
}

fn map_operation_id(id : @core.OperationId) -> UInt64 {
  match operation_ids.get(id) {
    Some(value) => value
    None => {
      let value = allocate_wit_id()
      operation_ids.set(id, value)
      value
    }
  }
}

fn map_registration_id(id : @core.RegistrationId) -> UInt64 {
  match registration_ids.get(id) {
    Some(value) => value
    None => {
      let value = allocate_wit_id()
      registration_ids.set(id, value)
      value
    }
  }
}

fn wit_error(error : Error) -> @types.Error_ {
  { kind: "error", detail: Some(error.to_string()) }
}

fn config_text(config : @json.Json) -> String {
  match config {
    @json.Json::String(text) => text
    _ => config.stringify()
  }
}

fn make_service_layers(
  conditions : String,
  scope_layers : Array[@json.Json],
) -> Array[String] {
  let layers = [conditions]
  for layer in scope_layers {
    layers.push(config_text(layer))
  }
  layers
}

fn add_definition_use(identity : String) -> Unit {
  guard identity != "" else { return }
  let count = match definition_use_counts.get(identity) {
    Some(count) => count
    None => 0
  }
  definition_use_counts[identity] = count + 1
}

fn release_definition_use(identity : String) -> Unit {
  match definition_use_counts.get(identity) {
    Some(count) =>
      if count > 1 {
        definition_use_counts[identity] = count - 1
      } else {
        definition_use_counts.remove(identity)
        @host.definition_unused(identity)
      }
    None => ()
  }
}

fn observe_definition_use(change : @core.StateChange) -> Unit {
  let snapshot = change.snapshot
  let instance = map_instance_id(snapshot.instance)
  let previous = definition_live.get(instance)
  match snapshot.state {
    @core.State::Removed =>
      match previous {
        Some(identity) => {
          definition_live.remove(instance)
          release_definition_use(identity)
        }
        None => ()
      }
    _ => {
      let identity = snapshot.definition
      if identity != "" {
        match previous {
          Some(old) =>
            if old != identity {
              release_definition_use(old)
              add_definition_use(identity)
              definition_live[instance] = identity
            }
          None => {
            add_definition_use(identity)
            definition_live[instance] = identity
          }
        }
      }
    }
  }
}

fn invalid_handle(kind : String) -> @types.Error_ {
  { kind, detail: None }
}

fn wit_state(state : @core.State) -> State {
  match state {
    @core.State::Waiting => State::WAITING
    @core.State::Starting => State::STARTING
    @core.State::Active => State::ACTIVE
    @core.State::Stopping => State::STOPPING
    @core.State::Failed => State::FAILED
    @core.State::Removed => State::REMOVED
  }
}

fn wit_phase(phase : @core.Phase) -> Phase {
  match phase {
    @core.Phase::Start => Phase::START
    @core.Phase::Run => Phase::RUN
    @core.Phase::Stop => Phase::STOP
    @core.Phase::Request => Phase::REQUEST
    @core.Phase::Observe => Phase::OBSERVE
  }
}

fn wit_failure(failure : @core.Failure) -> Failure {
  {
    instance: map_instance_id(failure.instance),
    activation: match failure.activation {
      Some(id) => map_activation_id(id)
      None => None
    },
    phase: wit_phase(failure.phase),
    cause: wit_error(failure.cause),
  }
}

fn wit_snapshot(snapshot : @core.Snapshot) -> Snapshot {
  {
    runtime: map_runtime_id(snapshot.runtime),
    scope: map_scope_id(snapshot.scope),
    instance: map_instance_id(snapshot.instance),
    activation: match snapshot.activation {
      Some(id) => map_activation_id(id)
      None => None
    },
    operation: match snapshot.operation {
      Some(id) => Some(map_operation_id(id))
      None => None
    },
    state: wit_state(snapshot.state),
    failures: snapshot.failures.map(fn(failure) { wit_failure(failure) }),
    pending_cleanup: FixedArray::from_array(
      snapshot.pending_cleanup.map(fn(id) { map_registration_id(id) }),
    ),
    pending_tasks: snapshot.pending_tasks.to_uint(),
  }
}

fn wit_operation_result(result : @core.OperationResult) -> OperationResult {
  match result {
    @core.OperationResult::Succeeded(snapshots) =>
      OperationResult::Succeeded(snapshots.map(fn(snapshot) { wit_snapshot(snapshot) }))
    @core.OperationResult::Failed(snapshots, failures) =>
      OperationResult::Failed((
        snapshots.map(fn(snapshot) { wit_snapshot(snapshot) }),
        failures.map(fn(failure) { wit_failure(failure) }),
      ))
    @core.OperationResult::Cancelled(snapshots, cause) =>
      OperationResult::Cancelled((
        snapshots.map(fn(snapshot) { wit_snapshot(snapshot) }),
        map_operation_id(cause),
      ))
  }
}

fn make_driver(background_group : @async-core.TaskGroup[Unit]) -> @lifecycle.Driver {
  @lifecycle.Driver::new(fn(body, completed) {
    let task = background_group.spawn(async fn() {
      let outcome : @lifecycle.Completion[Unit] = try {
        match @async-core.handle_cancellation(body) {
          Some(_) => @lifecycle.Succeeded(())
          None => @lifecycle.Cancelled
        }
      } catch {
        error => @lifecycle.Failed(error)
      }
      completed(outcome)
    }, allow_failure=true)
    @lifecycle.CancelHandle::new(fn() { task.cancel() })
  })
}

pub async fn create_runtime(
  background_group : @async-core.TaskGroup[Unit],
) -> Runtime {
  background_group.spawn_bg(async fn() { keeper_cond.wait() })
  ignore(@host.supported_services())
  ignore(@host.supported_events())
  let runtime = @core.Runtime::new(make_driver(background_group))
  ignore(
    runtime.observe(fn(change) { observe_definition_use(change) }),
  )
  let rep = allocate_rep()
  runtimes.set(rep, runtime)
  Runtime::new(rep)
}

pub fn Runtime::id(self : Runtime) -> UInt64 {
  let Runtime(rep) = self
  match runtimes.get(rep) {
    Some(runtime) => map_runtime_id(runtime.id())
    None => 0UL
  }
}

pub async fn install_child(
  activation : UInt64,
  definition : @definition.PluginDefinition,
  config : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Operation, @types.Error_] {
  ignore(background_group)
  defer { definition.drop() }
  match active_contexts.get(activation) {
    Some(context) =>
      match validate_definition(definition, config) {
        Err(error) => Err(error)
        Ok(_) =>
          match build_plugin(definition) {
            Err(error) => Err(error)
            Ok(plugin) =>
              try {
                let (_handle, operation) = context.install(
                  plugin,
                  @json.Json::string(config),
                )
                Ok(store_operation(context.observe_operation(operation)))
              } catch {
                error => Err(wit_error(error))
              }
          }
      }
    None =>
      Err(@types.Error_::{ kind: "unknown-activation", detail: None })
  }
}

pub fn Runtime::root(self : Runtime) -> Scope {
  let Runtime(rep) = self
  match runtimes.get(rep) {
    Some(runtime) => {
      let scope = runtime.root()
      let scope_rep = allocate_rep()
      scopes.set(scope_rep, scope)
      Scope::new(scope_rep)
    }
    None => abort("unknown runtime")
  }
}

pub async fn Runtime::close(
  self : Runtime,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Operation, @types.Error_] {
  ignore(background_group)
  let Runtime(rep) = self
  match runtimes.get(rep) {
    Some(runtime) => {
      let operation = runtime.close()
      let operation_rep = allocate_rep()
      operations.set(operation_rep, operation)
      Ok(Operation::new(operation_rep))
    }
    None => Err(invalid_handle("invalid-runtime"))
  }
}

pub fn Runtime::dtor(self : Runtime) -> Unit {
  let Runtime(rep) = self
  runtimes.remove(rep)
}

pub fn Scope::id(self : Scope) -> UInt64 {
  let Scope(rep) = self
  match scopes.get(rep) {
    Some(scope) => map_scope_id(scope.id())
    None => 0UL
  }
}

pub fn Scope::child(self : Scope) -> Result[Scope, @types.Error_] {
  let Scope(rep) = self
  match scopes.get(rep) {
    Some(scope) =>
      try {
        let child = scope.child()
        let child_rep = allocate_rep()
        scopes.set(child_rep, child)
        Ok(Scope::new(child_rep))
      } catch {
        error => Err(wit_error(error))
      }
    None => Err(invalid_handle("invalid-scope"))
  }
}

pub fn Scope::intercept(
  self : Scope,
  service : @types0.InterfaceId,
  condition : String,
) -> Result[Scope, @types.Error_] {
  let Scope(rep) = self
  match scopes.get(rep) {
    Some(scope) =>
      try {
        let key = service_key(@types0.Service::{ id: service, version: "" })
        let child = scope.intercept(key, @json.Json::string(condition))
        let child_rep = allocate_rep()
        scopes.set(child_rep, child)
        Ok(Scope::new(child_rep))
      } catch {
        error => Err(wit_error(error))
      }
    None => Err(invalid_handle("invalid-scope"))
  }
}

pub fn Scope::isolate_events(self : Scope) -> Result[Scope, @types.Error_] {
  let Scope(rep) = self
  match scopes.get(rep) {
    Some(scope) =>
      try {
        let isolated = scope.isolate_events()
        let isolated_rep = allocate_rep()
        scopes.set(isolated_rep, isolated)
        Ok(Scope::new(isolated_rep))
      } catch {
        error => Err(wit_error(error))
      }
    None => Err(invalid_handle("invalid-scope"))
  }
}

pub async fn Scope::close(
  self : Scope,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Operation, @types.Error_] {
  ignore(background_group)
  let Scope(rep) = self
  match scopes.get(rep) {
    Some(scope) => {
      let operation = scope.close()
      let operation_rep = allocate_rep()
      operations.set(operation_rep, operation)
      Ok(Operation::new(operation_rep))
    }
    None => Err(invalid_handle("invalid-scope"))
  }
}

pub fn Scope::dtor(self : Scope) -> Unit {
  let Scope(rep) = self
  scopes.remove(rep)
}

pub fn Operation::id(self : Operation) -> UInt64 {
  let Operation(rep) = self
  match operations.get(rep) {
    Some(operation) => map_operation_id(operation.id())
    None => 0UL
  }
}

pub async fn Operation::wait(
  self : Operation,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[OperationResult, @types.Error_] {
  ignore(background_group)
  let Operation(rep) = self
  match operations.get(rep) {
    Some(operation) =>
      try {
        Ok(wit_operation_result(operation.wait()))
      } catch {
        error => Err(wit_error(error))
      }
    None => Err(invalid_handle("invalid-operation"))
  }
}

pub fn Operation::outcome(self : Operation) -> OperationResult? {
  let Operation(rep) = self
  match operations.get(rep) {
    Some(operation) =>
      match operation.result() {
        Some(result) => Some(wit_operation_result(result))
        None => None
      }
    None => None
  }
}

pub fn Operation::dtor(self : Operation) -> Unit {
  let Operation(rep) = self
  operations.remove(rep)
}

pub fn Registration::id(self : Registration) -> UInt64 {
  let Registration(rep) = self
  match registrations.get(rep) {
    Some(handle) => map_instance_id(handle.id())
    None => 0UL
  }
}

pub fn Registration::snapshot(self : Registration) -> Snapshot {
  let Registration(rep) = self
  match registrations.get(rep) {
    Some(handle) => wit_snapshot(handle.snapshot())
    None => abort("unknown registration")
  }
}

pub fn Registration::dtor(self : Registration) -> Unit {
  let Registration(rep) = self
  registrations.remove(rep)
}

priv suberror PluginHostFailure {
  PluginHostFailure(String)
}

priv struct EventSubscription {
  activation : UInt64
  event : String
  scope : @identity.ScopeId
  priority : Int
  sequence : UInt64
}

priv struct WaterfallContinuation {
  chain : UInt64
  event_id : @types0.InterfaceId
  entries : Array[EventSubscription]
  index : Int
  terminal : String
}

let plugins_by_identity : Map[String, @core.Plugin[@json.Json]] = Map([])
let service_keys : Map[String, @service.ServiceKey[@core.ActivationId]] = Map([])

fn service_key(
  service : @types0.Service,
) -> @service.ServiceKey[@core.ActivationId] {
  let id = "\{service.id.package_name}/\{service.id.interface_name}"
  match service_keys.get(id) {
    Some(key) => key
    None => {
      // WIT の利用条件は provider が layers から合成する。ここの metadata は
      // 使わないため、任意の JSON を拒否する既定の合成を避ける。
      let key : @service.ServiceKey[@core.ActivationId] = @service.ServiceKey::new(
        id,
        merge=fn(_base, layer) { layer },
      )
      service_keys.set(id, key)
      key
    }
  }
}

fn host_error_text(error : @types0.Error_) -> String {
  match error.detail {
    Some(detail) => "\{error.kind}: \{detail}"
    None => error.kind
  }
}

async fn validate_identity(
  identity : String,
  config : String,
) -> Result[Unit, @types.Error_] {
  match @host.validate_config(identity, config) {
    Ok(_) => Ok(())
    Err(error) => Err(@types.Error_::{ kind: error.kind, detail: error.detail })
  }
}

async fn validate_definition(
  definition : @definition.PluginDefinition,
  config : String,
) -> Result[Unit, @types.Error_] {
  let lifecycle = definition.lifecycle()
  if lifecycle.validate {
    validate_identity(definition.identity(), config)
  } else {
    Ok(())
  }
}

fn build_plugin(
  definition : @definition.PluginDefinition,
) -> Result[@core.Plugin[@json.Json], @types.Error_] {
  let identity = definition.identity()
  match plugins_by_identity.get(identity) {
    Some(plugin) => Ok(plugin)
    None => {
      let provided_keys : Array[@service.ServiceKey[@core.ActivationId]] = []
      let provides : Array[@identity.KeyId] = []
      for service in definition.provides() {
        let key = service_key(service)
        provided_keys.push(key)
        provides.push(key.id())
      }
      let requirements : Array[@dependency.Requirement] = []
      for requirement in definition.requires() {
        let key = service_key(requirement.service)
        requirements.push(@dependency.Requirement::{
          key: key.id(),
          required: requirement.required,
        })
      }
      let start : async (@core.Context, @json.Json) -> Unit = async fn(
        context,
        config,
      ) {
        for key in provided_keys {
          context.provide(key, context.activation_id())
        }
        let config = config_text(config)
        let context_token = allocate_context_token()
        pending_contexts.set(context_token, context)
        defer { pending_contexts.remove(context_token) }
        let instance = map_instance_id(context.instance_id())
        match @host.start_activation(identity, instance, config, context_token) {
          Ok(activation) => {
            activation_ids.set(context.activation_id(), activation)
            ignore(
              context.effect(async fn(cleanup) {
                cleanup_contexts.set(activation, cleanup)
                defer { cleanup_contexts.remove(activation) }
                remove_event_subscriptions(activation)
                match @host.stop_activation(activation) {
                  Ok(_) =>
                    match @host.cleanup_activation(activation) {
                      Ok(_) => active_contexts.remove(activation)
                      Err(error) => raise PluginHostFailure(host_error_text(error))
                    }
                  Err(error) => raise PluginHostFailure(host_error_text(error))
                }
              }),
            )
          }
          Err(error) => raise PluginHostFailure(host_error_text(error))
        }
      }
      let plugin = @core.Plugin::new(
        start,
        definition=identity,
        provides=provides,
        requires=requirements,
      )
      plugins_by_identity.set(identity, plugin)
      Ok(plugin)
    }
  }
}

fn store_operation(operation : @core.Operation) -> Operation {
  let rep = allocate_rep()
  operations.set(rep, operation)
  Operation::new(rep)
}

pub async fn Scope::install(
  self : Scope,
  definition : @definition.PluginDefinition,
  config : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[(Registration, Operation), @types.Error_] {
  ignore(background_group)
  defer { definition.drop() }
  let Scope(rep) = self
  match scopes.get(rep) {
    Some(scope) =>
      match validate_definition(definition, config) {
        Err(error) => Err(error)
        Ok(_) =>
          match build_plugin(definition) {
            Err(error) => Err(error)
            Ok(plugin) =>
              try {
                let (handle, operation) = scope.install(
                  plugin,
                  @json.Json::string(config),
                )
                let registration_rep = allocate_rep()
                registrations.set(registration_rep, handle)
                Ok((
                  Registration::new(registration_rep),
                  store_operation(operation),
                ))
              } catch {
                error => Err(wit_error(error))
              }
          }
      }
    None => Err(invalid_handle("invalid-scope"))
  }
}

pub async fn Registration::update(
  self : Registration,
  definition : @definition.PluginDefinition,
  config : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Operation, @types.Error_] {
  ignore(background_group)
  defer { definition.drop() }
  let Registration(rep) = self
  match registrations.get(rep) {
    Some(handle) =>
      match validate_definition(definition, config) {
        Err(error) => Err(error)
        Ok(_) =>
          match build_plugin(definition) {
            Err(error) => Err(error)
            Ok(plugin) =>
              try {
                Ok(store_operation(handle.update(plugin, @json.Json::string(config))))
              } catch {
                error => Err(wit_error(error))
              }
          }
      }
    None => Err(invalid_handle("invalid-registration"))
  }
}

pub async fn Registration::replace(
  self : Registration,
  definition : @definition.PluginDefinition,
  config : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Operation, @types.Error_] {
  ignore(background_group)
  defer { definition.drop() }
  let Registration(rep) = self
  match registrations.get(rep) {
    Some(handle) =>
      match validate_definition(definition, config) {
        Err(error) => Err(error)
        Ok(_) =>
          match build_plugin(definition) {
            Err(error) => Err(error)
            Ok(plugin) =>
              try {
                Ok(
                  store_operation(
                    handle.replace(plugin, @json.Json::string(config)),
                  ),
                )
              } catch {
                error => Err(wit_error(error))
              }
          }
      }
    None => Err(invalid_handle("invalid-registration"))
  }
}

pub async fn Registration::remove(
  self : Registration,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Operation, @types.Error_] {
  ignore(background_group)
  let Registration(rep) = self
  match registrations.get(rep) {
    Some(handle) => Ok(store_operation(handle.remove()))
    None => Err(invalid_handle("invalid-registration"))
  }
}

pub async fn Registration::retry(
  self : Registration,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Operation, @types.Error_] {
  ignore(background_group)
  let Registration(rep) = self
  match registrations.get(rep) {
    Some(handle) =>
      try {
        Ok(store_operation(handle.retry()))
      } catch {
        error => Err(wit_error(error))
      }
    None => Err(invalid_handle("invalid-registration"))
  }
}

pub async fn Registration::retry_stop(
  self : Registration,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Operation, @types.Error_] {
  ignore(background_group)
  let Registration(rep) = self
  match registrations.get(rep) {
    Some(handle) => Ok(store_operation(handle.retry_stop()))
    None => Err(invalid_handle("invalid-registration"))
  }
}

fn loader_error(error : Error) -> @types.Error_ {
  match error {
    @loader.LoaderError::InvalidEntry(id) => {
      { kind: "invalid-entry", detail: Some(id) }
    }
    @loader.LoaderError::ApplyFailed(id, _) => {
      { kind: "apply-failed", detail: Some(id) }
    }
    @loader.LoaderError::ReconcileFailed(cause, _) => {
      { kind: "reconcile-failed", detail: Some(cause.to_string()) }
    }
    @loader.LoaderError::RecoveryFailed(cause) => {
      { kind: "recovery-failed", detail: Some(cause.to_string()) }
    }
    @loader.LoaderError::Closed => { kind: "closed", detail: None }
    _ => wit_error(error)
  }
}

pub fn create_loader(scope : Scope) -> Result[Loader, @types.Error_] {
  let Scope(rep) = scope
  match scopes.get(rep) {
    Some(scope) => {
      let loader = @loader.Loader::new(scope)
      let loader_rep = allocate_rep()
      loaders.set(loader_rep, loader)
      Ok(Loader::new(loader_rep))
    }
    None => Err(invalid_handle("invalid-scope"))
  }
}

pub async fn Loader::reconcile(
  self : Loader,
  entries : Array[LoaderEntry],
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Unit, @types.Error_] {
  ignore(background_group)
  defer {
    for entry in entries {
      entry.definition.drop()
    }
  }
  let Loader(rep) = self
  match loaders.get(rep) {
    Some(loader) => {
      let local_entries : Array[@loader.Entry] = []
      let validations : Array[(String, String, Bool)] = []
      for entry in entries {
        match build_plugin(entry.definition) {
          Err(error) => return Err(error)
          Ok(plugin) => {
            let lifecycle = entry.definition.lifecycle()
            validations.push((
              entry.definition.identity(),
              entry.config,
              lifecycle.validate,
            ))
            local_entries.push(
              @loader.Entry::new(
                entry.id,
                plugin,
                @json.Json::string(entry.config),
                enabled=entry.enabled,
              ),
            )
          }
        }
      }
      for validation in validations {
        let (identity, config, validate) = validation
        if validate {
          match validate_identity(identity, config) {
            Err(error) => return Err(error)
            Ok(_) => ()
          }
        }
      }
      try {
        loader.reconcile(local_entries)
        Ok(())
      } catch {
        error => Err(loader_error(error))
      }
    }
    None => Err(invalid_handle("invalid-loader"))
  }
}

pub fn Loader::snapshots(self : Loader) -> Array[LoaderSnapshot] {
  let Loader(rep) = self
  match loaders.get(rep) {
    Some(loader) =>
      loader.snapshots().map(fn(snapshot) {
        {
          id: snapshot.id,
          enabled: snapshot.enabled,
          instance: snapshot.instance.map(fn(instance) { wit_snapshot(instance) }),
        }
      })
    None => []
  }
}

pub async fn Loader::close(
  self : Loader,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Unit, @types.Error_] {
  ignore(background_group)
  let Loader(rep) = self
  match loaders.get(rep) {
    Some(loader) =>
      try {
        loader.close()
        Ok(())
      } catch {
        error => Err(loader_error(error))
      }
    None => Err(invalid_handle("invalid-loader"))
  }
}

pub fn Loader::dtor(self : Loader) -> Unit {
  let Loader(rep) = self
  loaders.remove(rep)
}

fn event_key(event_id : @types0.InterfaceId) -> String {
  "\{event_id.package_name}/\{event_id.interface_name}"
}

fn activation_event_scope(activation : UInt64) -> @identity.ScopeId? {
  match cleanup_contexts.get(activation) {
    Some(cleanup) => Some(cleanup.event_scope())
    None =>
      match active_contexts.get(activation) {
        Some(context) => Some(context.event_scope())
        None => None
      }
  }
}

pub async fn event_subscribe(
  activation : UInt64,
  event_id : @types0.InterfaceId,
  priority : Int,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[UInt64, @types.Error_] {
  ignore(background_group)
  let scope = match activation_event_scope(activation) {
    Some(scope) => scope
    None => return Err({ kind: "unknown-activation", detail: None })
  }
  let id = next_event_subscription.val
  next_event_subscription.val += 1UL
  let sequence = next_event_sequence.val
  next_event_sequence.val += 1UL
  event_subscriptions.set(id, {
    activation,
    event: event_key(event_id),
    scope,
    priority,
    sequence,
  })
  Ok(id)
}

fn event_subscriptions_for(
  activation : UInt64,
  event_id : @types0.InterfaceId,
) -> Result[Array[EventSubscription], @types.Error_] {
  let scope = match activation_event_scope(activation) {
    Some(scope) => scope
    None => return Err({ kind: "unknown-activation", detail: None })
  }
  let event = event_key(event_id)
  let entries : Array[EventSubscription] = []
  for subscription in event_subscriptions.values().collect() {
    if subscription.event == event && subscription.scope == scope {
      entries.push(subscription)
    }
  }
  entries.sort_by(fn(a, b) {
    let priority = a.priority.compare(b.priority)
    if priority != 0 {
      priority
    } else {
      a.sequence.compare(b.sequence)
    }
  })
  Ok(entries)
}

pub async fn event_dispatch(
  activation : UInt64,
  event_id : @types0.InterfaceId,
  token : UInt64,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Unit, @types.Error_] {
  ignore(background_group)
  let entries = match event_subscriptions_for(activation, event_id) {
    Ok(entries) => entries
    Err(error) => return Err(error)
  }
  let mut first_error : @types.Error_? = None
  for subscription in entries {
    match @host.dispatch_handler(subscription.activation, event_id, token) {
      Ok(_) => ()
      Err(error) => {
        if first_error is None {
          first_error = Some(@types.Error_::{
            kind: error.kind,
            detail: error.detail,
          })
        }
      }
    }
  }
  match first_error {
    Some(error) => Err(error)
    None => Ok(())
  }
}

pub async fn event_dispatch_decision(
  activation : UInt64,
  event_id : @types0.InterfaceId,
  token : UInt64,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[String?, @types.Error_] {
  ignore(background_group)
  let entries = match event_subscriptions_for(activation, event_id) {
    Ok(entries) => entries
    Err(error) => return Err(error)
  }
  for subscription in entries {
    match @host.dispatch_handler_decision(subscription.activation, event_id, token) {
      Ok(stop) =>
        match stop {
          Some(payload) => return Ok(Some(payload))
          None => ()
        }
      Err(error) =>
        return Err(@types.Error_::{ kind: error.kind, detail: error.detail })
    }
  }
  Ok(None)
}

pub async fn event_dispatch_parallel(
  activation : UInt64,
  event_id : @types0.InterfaceId,
  token : UInt64,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Array[EventOutcome], @types.Error_] {
  let entries = match event_subscriptions_for(activation, event_id) {
    Ok(entries) => entries
    Err(error) => return Err(error)
  }
  let tasks : Array[@async-core.Task[EventOutcome]] = []
  for subscription in entries {
    let handler_activation = subscription.activation
    let task = background_group.spawn(async fn() {
      match @host.dispatch_handler_parallel(handler_activation, event_id, token) {
        Ok(value) => EventOutcome::Success(value)
        Err(error) =>
          EventOutcome::Failed(@types.Error_::{
            kind: error.kind,
            detail: error.detail,
          })
      }
    }, allow_failure=true)
    tasks.push(task)
  }
  let outcomes : Array[EventOutcome] = []
  for task in tasks {
    outcomes.push(task.wait())
  }
  Ok(outcomes)
}

fn allocate_waterfall_continuation(
  chain : UInt64,
  event_id : @types0.InterfaceId,
  entries : Array[EventSubscription],
  index : Int,
  terminal : String,
) -> UInt64 {
  let id = next_waterfall_continuation.val
  next_waterfall_continuation.val += 1UL
  waterfall_continuations.set(id, {
    chain,
    event_id,
    entries,
    index,
    terminal,
  })
  id
}

fn cleanup_waterfall_chain(chain : UInt64) -> Unit {
  let ids = waterfall_continuations
    .iter()
    .filter(fn(entry) { entry.1.chain == chain })
    .map(fn(entry) { entry.0 })
    .collect()
  for id in ids {
    waterfall_continuations.remove(id)
  }
}

async fn dispatch_waterfall_step(
  chain : UInt64,
  event_id : @types0.InterfaceId,
  entries : Array[EventSubscription],
  index : Int,
  terminal : String,
  input : String,
) -> Result[String, @types.Error_] {
  if index >= entries.length() {
    return Ok(terminal)
  }
  let continuation = allocate_waterfall_continuation(
    chain,
    event_id,
    entries,
    index + 1,
    terminal,
  )
  match @host.dispatch_handler_waterfall(entries[index].activation, event_id, continuation, input) {
    Ok(value) => Ok(value)
    Err(error) =>
      Err(@types.Error_::{ kind: error.kind, detail: error.detail })
  }
}

pub async fn event_dispatch_waterfall(
  activation : UInt64,
  event_id : @types0.InterfaceId,
  input : String,
  terminal : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[String, @types.Error_] {
  ignore(background_group)
  let entries = match event_subscriptions_for(activation, event_id) {
    Ok(entries) => entries
    Err(error) => return Err(error)
  }
  let chain = next_waterfall_chain.val
  next_waterfall_chain.val += 1UL
  defer { cleanup_waterfall_chain(chain) }
  dispatch_waterfall_step(chain, event_id, entries, 0, terminal, input)
}

pub async fn event_waterfall_continue(
  continuation : UInt64,
  input : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[String, @types.Error_] {
  ignore(background_group)
  let record = match waterfall_continuations.get(continuation) {
    Some(record) => record
    None =>
      return Err(@types.Error_::{
        kind: "unknown-waterfall-continuation",
        detail: None,
      })
  }
  waterfall_continuations.remove(continuation)
  dispatch_waterfall_step(
    record.chain,
    record.event_id,
    record.entries,
    record.index,
    record.terminal,
    input,
  )
}

pub async fn event_unsubscribe(
  subscription : UInt64,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Unit, @types.Error_] {
  ignore(background_group)
  event_subscriptions.remove(subscription)
  Ok(())
}

fn remove_event_subscriptions(activation : UInt64) -> Unit {
  let ids = event_subscriptions
    .iter()
    .filter(fn(entry) { entry.1.activation == activation })
    .map(fn(entry) { entry.0 })
    .collect()
  for id in ids {
    event_subscriptions.remove(id)
  }
}

pub fn register_active_context(
  activation : UInt64,
  context : @core.Context,
) -> Unit {
  active_contexts.set(activation, context)
}

pub async fn acquire_service(
  activation : UInt64,
  service : @types0.InterfaceId,
  conditions : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[(UInt64, @types.ServiceContext), @types.Error_] {
  ignore(background_group)
  match cleanup_contexts.get(activation) {
    Some(cleanup) =>
      try {
        let key = service_key(@types0.Service::{ id: service, version: "" })
        let provider_activation = cleanup.service(key).call(async fn(activation) {
          activation
        })
        match activation_ids.get(provider_activation) {
          Some(host_activation) =>
            Ok(
              (
                host_activation,
                @types.create_service_context(
                  make_service_layers(conditions, cleanup.service_layers(key)),
                ),
              ),
            )
          None => Err({ kind: "provider-not-active", detail: None })
        }
      } catch {
        error => Err(wit_error(error))
      }
    None =>
      match active_contexts.get(activation) {
        None => Err({ kind: "unknown-activation", detail: None })
        Some(context) =>
          try {
            let key = service_key(@types0.Service::{ id: service, version: "" })
            let provider_activation = context.service(key).call(async fn(activation) {
              activation
            })
            match activation_ids.get(provider_activation) {
              Some(host_activation) =>
                Ok(
                  (
                    host_activation,
                    @types.create_service_context(
                      make_service_layers(conditions, context.service_layers(key)),
                    ),
                  ),
                )
              None => Err({ kind: "provider-not-active", detail: None })
            }
          } catch {
            error => Err(wit_error(error))
          }
      }
  }
}

pub async fn acquire_optional_service(
  activation : UInt64,
  service : @types0.InterfaceId,
  conditions : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[(UInt64, @types.ServiceContext)?, @types.Error_] {
  ignore(background_group)
  match cleanup_contexts.get(activation) {
    Some(cleanup) =>
      try {
        let key = service_key(@types0.Service::{ id: service, version: "" })
        match cleanup.optional_service(key) {
          None => Ok(None)
          Some(service_ref) => {
            let provider_activation = service_ref.call(async fn(activation) {
              activation
            })
            match activation_ids.get(provider_activation) {
              Some(host_activation) =>
                Ok(
                  Some(
                    (
                      host_activation,
                      @types.create_service_context(
                        make_service_layers(
                          conditions,
                          cleanup.service_layers(key),
                        ),
                      ),
                    ),
                  ),
                )
              None => Err({ kind: "provider-not-active", detail: None })
            }
          }
        }
      } catch {
        error => Err(wit_error(error))
      }
    None =>
      match active_contexts.get(activation) {
        None => Err({ kind: "unknown-activation", detail: None })
        Some(context) =>
          try {
            let key = service_key(@types0.Service::{ id: service, version: "" })
            match context.optional_service(key) {
              None => Ok(None)
              Some(service_ref) => {
                let provider_activation = service_ref.call(async fn(activation) {
                  activation
                })
                match activation_ids.get(provider_activation) {
                  Some(host_activation) =>
                    Ok(
                      Some(
                        (
                          host_activation,
                          @types.create_service_context(
                            make_service_layers(
                              conditions,
                              context.service_layers(key),
                            ),
                          ),
                        ),
                      ),
                    )
                  None => Err({ kind: "provider-not-active", detail: None })
                }
              }
            }
          } catch {
            error => Err(wit_error(error))
          }
      }
  }
}
