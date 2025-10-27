use bytemuck::{Pod, Zeroable};
use pinocchio::{
    account_info::{AccountInfo, RefMut},
    program_error::ProgramError,
    pubkey::Pubkey,
};

#[repr(C)]
#[derive(Pod, Zeroable, Copy, Clone, Debug, Default, PartialEq)]
pub struct Fundraiser {
    pub creator: Pubkey, //32
    pub mint: Pubkey, //32
    pub goal_amount: u64, //8
    pub amount_raised: u64, //8
    pub deadline: i64, //8
    pub created_at: i64, //8
    pub bump: u8, //1
    pub _padding: [u8; 7], //7 {97 + 7 = 104 which is a multiple of 8 which is the largest byte aligned (u64/i64)}
} 

impl Fundraiser {
    pub const LEN: usize = core::mem::size_of::<Self>();

    pub const SEED: &'static str = "fundraiser";

    pub fn to_bytes(&self) -> Vec<u8> {
        bytemuck::bytes_of(self).to_vec()
    }
}
