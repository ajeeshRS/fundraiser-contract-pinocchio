use pinocchio::{
    account_info::AccountInfo,
    instruction::{Seed, Signer},
    program_error::ProgramError,
    pubkey,
    sysvars::{clock::Clock, Sysvar},
    ProgramResult,
};

use crate::state::Fundraiser;

pub fn process_claim_tokens(accounts: &[AccountInfo], _data: &[u8]) -> ProgramResult {
    let [creator, mint, fundraiser, vault, creator_ata, _system_program, _token_program, _associated_token_program, _rent_sysvar @ ..] =
        accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    assert!(creator.is_signer(), "creator should be a signer");
    assert!(
        fundraiser.is_owned_by(&crate::ID),
        "Fundraiser account should be owned by this program"
    );

    let amount;

    {
        let data = &mut fundraiser.try_borrow_mut_data()?;

        let fundraiser_pda_state = &mut bytemuck::from_bytes_mut::<Fundraiser>(data);

        amount = fundraiser_pda_state.amount_raised;

        let now = Clock::get()?.unix_timestamp;

        assert!(
            fundraiser_pda_state.amount_raised >= fundraiser_pda_state.goal_amount,
            "Goal amount not reached"
        );
        assert!(
            now >= fundraiser_pda_state.deadline,
            "Deadline not elapsed yet."
        )
    }

    let fundraiser_seeds = [Fundraiser::SEED.as_ref(), creator.key().as_ref()];

    let (fundraiser_pda, fp_bump) = pubkey::find_program_address(&fundraiser_seeds, &crate::ID);

    assert_eq!(
        &fundraiser_pda,
        fundraiser.key(),
        "Fundraiser does not match"
    );

    {
        let vault_ata = pinocchio_token::state::TokenAccount::from_account_info(&vault)?;

        let mint_state = pinocchio_token::state::Mint::from_account_info(&mint)?;

        assert_eq!(vault_ata.owner(), fundraiser.key(), "owner doesn't match");
        assert!(mint_state.is_initialized(), "Mint doesn't initialized");
        assert_eq!(vault_ata.mint(), mint.key(), "Invalid mint");
    }
    {
        let creator_ata_info =
            pinocchio_token::state::TokenAccount::from_account_info(&creator_ata)?;

        assert!(
            creator_ata_info.owner() == creator.key(),
            "creator ata owner does not match"
        );
    }

    {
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
            to: creator_ata,
            authority: fundraiser,
            amount,
        }
        .invoke_signed(&[seeds])?;

        // closing the vault
        let seeds = Signer::from(&seed);

        pinocchio_token::instructions::CloseAccount {
            account: vault,
            destination: creator,
            authority: fundraiser,
        }
        .invoke_signed(&[seeds])?;
    }

    Ok(())
}
