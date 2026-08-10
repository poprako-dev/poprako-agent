pub enum Error<I> {
    InvalidState,
    UnknownToolCall { call_id: I },
    DuplicateToolCall { call_id: I },
}
