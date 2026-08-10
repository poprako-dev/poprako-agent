use crate::cell::context::message::Message;

pub mod model;
pub mod tool;

pub mod message;

pub trait Context: Clone {
    type Message: Message;

    fn append(&mut self, message: Self::Message);
}
