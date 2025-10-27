use bytemuck::{Pod, Zeroable};
use pinocchio::{
    account_info::AccountInfo,
    instruction::{Seed, Signer},
    program_error::ProgramError,
    pubkey,
    sysvars::{rent::Rent, Sysvar},
    ProgramResult,
};
use pinocchio_system::instructions::CreateAccount;

use crate::state::{Contributor, Fundraiser};

#[repr(C)]
#[derive(Pod, Zeroable, Copy, Clone, Debug, PartialEq)]
pub struct ContribteData {
    pub amount: u64,
}

impl ContribteData {
    pub fn to_bytes(&self) -> Vec<u8> {
        bytemuck::bytes_of(self).to_vec()
    }
}

pub fn process_contribute(accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let [creator, contributor, mint, fundraiser, vault, contributor_ata, contributor_pda, _system_program, _token_program, _associated_token_program, _rent_sysvar @ ..] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    assert!(contributor.is_signer(), "contributor should be a signer");
    assert!(
        fundraiser.is_owned_by(&crate::ID),
        "Fundraiser account should be owned by this program"
    );

    let ix_data = bytemuck::try_pod_read_unaligned::<ContribteData>(data)
        .map_err(|_| pinocchio::program_error::ProgramError::InvalidInstructionData)?;


    let fundraiser_seeds = [Fundraiser::SEED.as_ref(), creator.key().as_ref()];
    let fundraiser_pda = pubkey::find_program_address(&fundraiser_seeds, &crate::ID);

    
    let contributor_seeds = [Contributor::SEED.as_ref(), contributor.key().as_ref()];
    let (contributor_pda_derived, cp_bump) =
    pubkey::find_program_address(&contributor_seeds, &crate::ID);
    
    assert_eq!(
        &fundraiser_pda.0,
        fundraiser.key(),
        "Fundraiser does not match"
    );
    assert_eq!(
        &contributor_pda_derived,
        contributor_pda.key(),
        "contributor pda's doesn't match"
    );
    {
        let vault_ata = pinocchio_token::state::TokenAccount::from_account_info(&vault)?;

        let contributor_ata_info =
        pinocchio_token::state::TokenAccount::from_account_info(&contributor_ata)?;
        
        let mint_state = pinocchio_token::state::Mint::from_account_info(&mint)?;
        

        assert_eq!(vault_ata.owner(), fundraiser.key(), "owner doesn't match");
        assert!(mint_state.is_initialized(), "Mint doesn't initialized");
        assert_eq!(vault_ata.mint(), mint.key(), "Invalid mint");
        assert_eq!(
            contributor_ata_info.owner(),
            contributor.key(),
            "contributer ata owner does not match"
        );
    }

    pinocchio_token::instructions::Transfer {
        from: contributor_ata,
        to: vault,
        authority: contributor,
        amount: ix_data.amount,
    }
    .invoke()?;

    let bump = [cp_bump];
    let seeds = [
        Seed::from(Contributor::SEED.as_bytes()),
        Seed::from(contributor.key()),
        Seed::from(&bump),
    ];

    let signer_seeds = Signer::from(&seeds);

    CreateAccount {
        from: contributor,
        lamports: Rent::get()?.minimum_balance(Contributor::LEN),
        owner: &crate::ID,
        space: Contributor::LEN as u64,
        to: contributor_pda,
    }
    .invoke_signed(&[signer_seeds])?;

    let data = &mut contributor_pda.try_borrow_mut_data()?;
    let contributor_pda_state = &mut bytemuck::from_bytes_mut::<Contributor>(data);


    contributor_pda_state.amount = ix_data.amount;
    contributor_pda_state.bump = cp_bump;


    let fundraiser_state_data = &mut fundraiser.try_borrow_mut_data()?;
    let fundraiser_state = &mut bytemuck::from_bytes_mut::<Fundraiser>(fundraiser_state_data);


    let updated_amount_raised = fundraiser_state
        .amount_raised
        .checked_add(ix_data.amount)
        .unwrap();

    fundraiser_state.amount_raised = updated_amount_raised;

    Ok(())
}
