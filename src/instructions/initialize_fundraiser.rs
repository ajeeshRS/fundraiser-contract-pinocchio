use bytemuck::{Pod, Zeroable};
use pinocchio::{
    account_info::AccountInfo,
    instruction::{Seed, Signer},
    program_error::ProgramError,
    pubkey,
    sysvars::{self, clock::Clock, rent::Rent, Sysvar},
    ProgramResult,
};
use pinocchio_system::instructions::CreateAccount;

use crate::state::Fundraiser;

#[repr(C)]
#[derive(Pod, Zeroable, Copy, Clone, Debug, PartialEq)]
pub struct InitializeFundraiserData {
    pub goal_amount: u64,
    pub deadline: u64,
}

impl InitializeFundraiserData {
    pub fn to_bytes(&self) -> Vec<u8> {
        bytemuck::bytes_of(self).to_vec()
    }
}

pub fn process_initialize_fundraiser(accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [creator, mint, fundraiser, vault, _system_program, _token_program, _associated_token_program, _rent_sysvar @ ..] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    assert!(creator.is_signer(), "creator should be a signer");

    let ix_data = bytemuck::try_pod_read_unaligned::<InitializeFundraiserData>(data)
        .map_err(|_| pinocchio::program_error::ProgramError::InvalidInstructionData)?;


    let fundraiser_keys = [Fundraiser::SEED.as_ref(), creator.key().as_ref()];
    let (fundraiser_pda, bump) = pubkey::find_program_address(&fundraiser_keys, &crate::ID);


    let vault_ata = pinocchio_token::state::TokenAccount::from_account_info(&vault)?;

    let mint_state = pinocchio_token::state::Mint::from_account_info(&mint)?;

    assert_eq!(&fundraiser_pda, fundraiser.key(), "Invalid fundraiser pda");
    assert_eq!(vault_ata.owner(), fundraiser.key(), "owner doesn't match");
    assert!(mint_state.is_initialized(), "Mint doesn't initialized");
    assert_eq!(vault_ata.mint(), mint.key(), "Invalid mint");

    let initial_bump = bump;
    let bump = [initial_bump];
    let seed = [
        Seed::from(Fundraiser::SEED.as_bytes()),
        Seed::from(creator.key()),
        Seed::from(&bump),
    ];
    let seeds = Signer::from(&seed);

    CreateAccount {
        from: creator,
        lamports: Rent::get()?.minimum_balance(Fundraiser::LEN),
        owner: &crate::ID,
        space: Fundraiser::LEN as u64,
        to: fundraiser,
    }
    .invoke_signed(&[seeds])?;

    let data = &mut fundraiser.try_borrow_mut_data()?;

    let fundraiser_state = &mut bytemuck::from_bytes_mut::<Fundraiser>(data);

    let deadline = Clock::get()?.unix_timestamp + (ix_data.deadline as i64) * 24 * 60 * 60;

    fundraiser_state.goal_amount = ix_data.goal_amount;
    fundraiser_state.bump = initial_bump;
    fundraiser_state.amount_raised = 0;
    fundraiser_state.deadline = deadline;
    fundraiser_state.creator = *creator.key();
    fundraiser_state.mint = *mint.key();
    fundraiser_state.created_at = sysvars::clock::Clock::get()?.unix_timestamp;

    Ok(())
}
