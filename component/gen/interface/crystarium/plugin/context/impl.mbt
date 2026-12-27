let contexts : Map[Int, @core.Context] = Map([])
let activation_ids : Map[Int, UInt64] = Map([])
let next_context_rep : Ref[Int] = Ref(1)

pub fn create_context(context : @core.Context, activation_id : UInt64) -> Context {
  let rep = next_context_rep.val
  next_context_rep.val += 1
  contexts.set(rep, context)
  activation_ids.set(rep, activation_id)
  Context::new(rep)
}

pub fn Context::activation_id(self : Context) -> UInt64 {
  let Context(rep) = self
  match activation_ids.get(rep) {
    Some(id) => id
    None => 0UL
  }
}

pub async fn Context::effect(
  self : Context,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Unit, @types.Error_] {
  ignore(background_group)
  let Context(rep) = self
  match activation_ids.get(rep) {
    Some(id) =>
      match @host.create_effect(id) {
        Ok(_) => Ok(())
        Err(error) =>
          Err(@types.Error_::{ kind: error.kind, detail: error.detail })
      }
    None =>
      Err(@types.Error_::{ kind: "unknown-context", detail: None })
  }
}

pub async fn Context::install(
  self : Context,
  name : String,
  config : String,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[Unit, @types.Error_] {
  ignore(background_group)
  let Context(rep) = self
  match activation_ids.get(rep) {
    Some(id) =>
      match @host.install_child(id, name, config) {
        Ok(_) => Ok(())
        Err(error) =>
          Err(@types.Error_::{ kind: error.kind, detail: error.detail })
      }
    None =>
      Err(@types.Error_::{ kind: "unknown-context", detail: None })
  }
}

pub async fn Context::activation_future(
  self : Context,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[@async-core.Future[UInt64], @types.Error_] {
  ignore(background_group)
  let Context(rep) = self
  match activation_ids.get(rep) {
    Some(id) =>
      match @host.activation_future(id) {
        Ok(future) => Ok(future)
        Err(error) =>
          Err(@types.Error_::{ kind: error.kind, detail: error.detail })
      }
    None =>
      Err(@types.Error_::{ kind: "unknown-context", detail: None })
  }
}

pub async fn Context::activation_stream(
  self : Context,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[@async-core.Stream[UInt64], @types.Error_] {
  ignore(background_group)
  let Context(rep) = self
  match activation_ids.get(rep) {
    Some(id) =>
      match @host.activation_stream(id) {
        Ok(stream) => Ok(stream)
        Err(error) =>
          Err(@types.Error_::{ kind: error.kind, detail: error.detail })
      }
    None =>
      Err(@types.Error_::{ kind: "unknown-context", detail: None })
  }
}

pub fn Context::dtor(self : Context) -> Unit {
  let Context(rep) = self
  contexts.remove(rep)
  activation_ids.remove(rep)
}
