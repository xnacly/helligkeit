//! [Device] for [helligkeit_ddc::Ddc], which only knows about displays and not
//! about helligkeit's device classes and ranking

use std::io;

use helligkeit_ddc::Ddc;

use crate::device::{Class, Device};

impl Device for Ddc {
    fn name(&self) -> &str {
        Ddc::name(self)
    }

    fn class(&self) -> Class {
        Class::Ddc
    }

    fn get(&self) -> io::Result<usize> {
        Ddc::get(self)
    }

    fn max(&self) -> io::Result<usize> {
        Ddc::max(self)
    }

    fn set(&self, b: usize) -> io::Result<()> {
        Ddc::set(self, b)
    }
}
