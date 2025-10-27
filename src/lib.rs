use pinocchio::{account_info::AccountInfo, entrypoint, pubkey::Pubkey, ProgramResult};

use crate::instructions::FundraiserInstructions;

pub mod instructions;
pub mod state;
pub mod tests;

entrypoint!(process_instruction);

pinocchio_pubkey::declare_id!("QXepdRwsvSXMpr6Ryzg3g6FLmhxavBjPJmDfUYzESHp");

fn process_instruction(
    _program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let (discriminator, data) = instruction_data
        .split_first()
        .ok_or(pinocchio::program_error::ProgramError::InvalidInstructionData)?;

    match FundraiserInstructions::try_from(discriminator)? {
        FundraiserInstructions::Initialize => {
            pinocchio_log::log!("Got it to entry");
            instructions::process_initialize_fundraiser(accounts, data)?;
        }
        FundraiserInstructions::Contribute => {
            pinocchio_log::log!("Got it to entry");
            instructions::process_contribute(accounts, data)?;
        }
        FundraiserInstructions::Refund => {
            pinocchio_log::log!("Got it to entry");
            instructions::process_refund(accounts, data)?;
        }
        FundraiserInstructions::ClaimTokens => {
            pinocchio_log::log!("Got it to entry");
            instructions::process_claim_tokens(accounts, data)?;
        }
    }

    Ok(())
}
