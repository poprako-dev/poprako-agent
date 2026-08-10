pub enum State<I>
where
    I: Eq,
{
    Standby,
    WaitModel,
    WaitTools { pending: Vec<I> },
}
