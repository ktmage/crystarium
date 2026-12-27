pub async fn context_for(
  token : UInt64,
  activation : UInt64,
  background_group : @async-core.TaskGroup[Unit],
) -> Result[@context.Context, @types.Error_] {
  ignore(background_group)
  match @operations.pending_context(token) {
    Some(context) => {
      @operations.register_active_context(activation, context)
      Ok(@context.create_context(context, activation))
    }
    None => Err({ kind: "unknown-context", detail: None })
  }
}
