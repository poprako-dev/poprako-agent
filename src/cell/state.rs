pub enum State<I> {
    Standby,
    WaitModel,
    WaitTools { pending: Vec<I> },
}
