use pinocchio::{
    account_info::AccountInfo,
    instruction::{Seed, Signer},
    program_error::ProgramError,
    pubkey,
    sysvars::{clock::Clock, Sysvar},
    ProgramResult,
};

use crate::state::{Contributor, Fundraiser};

pub fn process_refund(accounts: &[AccountInfo], _data: &[u8]) -> ProgramResult {
    let [creator, contributor, mint, fundraiser, vault, contributor_ata, contributor_pda, _system_program, _token_program, _associated_token_program, _rent_sysvar @ ..] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    assert!(creator.is_signer(), "creator should be a signer");
    assert!(
        fundraiser.is_owned_by(&crate::ID),
        "Fundraiser account should be owned by this program"
    );

    let fundraiser_seeds = [Fundraiser::SEED.as_ref(), creator.key().as_ref()];

    let (fundraiser_pda, fp_bump) = pubkey::find_program_address(&fundraiser_seeds, &crate::ID);

    assert_eq!(
        &fundraiser_pda,
        fundraiser.key(),
        "Fundraiser does not match"
    );

    let contributor_seeds = [Contributor::SEED.as_ref(), contributor.key().as_ref()];

    let (contributor_pda_derived, _cp_bump) =
        pubkey::find_program_address(&contributor_seeds, &crate::ID);

    assert_eq!(
        &contributor_pda_derived,
        contributor_pda.key(),
        "contributor pda's doesn't match"
    );

    {
        let fundraiser_state_data = &mut fundraiser.try_borrow_mut_data()?;

        let fundraiser_state = &mut bytemuck::from_bytes_mut::<Fundraiser>(fundraiser_state_data);

        let now = Clock::get()?.unix_timestamp;

        assert!(
            fundraiser_state.amount_raised < fundraiser_state.goal_amount,
            "Goal amount reached!"
        );
        assert!(now > fundraiser_state.deadline, "Deadline not elapsed");
    }

    {
        let vault_ata = pinocchio_token::state::TokenAccount::from_account_info(&vault)?;

        let mint_state = pinocchio_token::state::Mint::from_account_info(&mint)?;

        let contributor_ata_info =
            pinocchio_token::state::TokenAccount::from_account_info(&contributor_ata)?;


        assert_eq!(vault_ata.owner(), fundraiser.key(), "owner doesn't match");
        assert!(mint_state.is_initialized(), "Mint doesn't initialized");
        assert_eq!(vault_ata.mint(), mint.key(), "Invalid mint");
        assert_eq!(
            contributor_ata_info.owner(),
            contributor.key(),
            "contributer ata owner does not match"
        );
    }

    {
        let data = &mut contributor_pda.try_borrow_mut_data()?;

        let contributor_pda_state = &mut bytemuck::from_bytes_mut::<Contributor>(data);

        let initial_bump = fp_bump;
        let bump = [initial_bump];
        let seed = [
            Seed::from(Fundraiser::SEED.as_bytes()),
            Seed::from(creator.key()),
            Seed::from(&bump),
        ];

        let seeds = Signer::from(&seed);

        pinocchio_token::instructions::Transfer {
            from: vault,
            to: contributor_ata,
            authority: fundraiser,
            amount: contributor_pda_state.amount,
        }
        .invoke_signed(&[seeds])?;
    }

    let data = &mut contributor_pda.try_borrow_mut_data()?;
    let contributor_pda_state = &mut bytemuck::from_bytes_mut::<Contributor>(data);

    contributor_pda_state.amount = 0;

    // decreasing the amount raised- cause refunding the amount for the contributor
    let fundraiser_state_data = &mut fundraiser.try_borrow_mut_data()?;
    let fundraiser_state = &mut bytemuck::from_bytes_mut::<Fundraiser>(fundraiser_state_data);


    let updated_amount_raised = fundraiser_state
        .amount_raised
        .checked_sub(contributor_pda_state.amount)
        .unwrap();

    fundraiser_state.amount_raised = updated_amount_raised;

    Ok(())
}
