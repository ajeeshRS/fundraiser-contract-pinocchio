use bytemuck::{Pod, Zeroable};
use pinocchio::{
    account_info::{AccountInfo, RefMut},
    program_error::ProgramError,
    pubkey::Pubkey,
};

#[repr(C)]
#[derive(Pod, Zeroable, Copy, Clone, Debug, Default, PartialEq)]
pub struct Contributor {
    pub amount: u64, //8
    pub bump: u8,    //1
    pub _padding: [u8; 7],
}

impl Contributor {
    pub const LEN: usize = core::mem::size_of::<Self>();

    pub const SEED: &'static str = "contributor";

    pub fn to_bytes(&self) -> Vec<u8> {
        bytemuck::bytes_of(self).to_vec()
    }
}
