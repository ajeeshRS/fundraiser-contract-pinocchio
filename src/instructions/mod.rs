pub mod initialize_fundraiser;
pub use initialize_fundraiser::*;

pub mod contribute;
pub use contribute::*;

pub mod refund;
pub use refund::*;

pub mod claim_tokens;
pub use claim_tokens::*;

pub enum FundraiserInstructions {
    Initialize = 0,
    Contribute = 1,
    Refund = 2,
    ClaimTokens = 3,
}

impl TryFrom<&u8> for FundraiserInstructions {
    type Error = pinocchio::program_error::ProgramError;

    fn try_from(value: &u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(FundraiserInstructions::Initialize),
            1 => Ok(FundraiserInstructions::Contribute),
            2 => Ok(FundraiserInstructions::Refund),
            3 => Ok(FundraiserInstructions::ClaimTokens),
            _ => Err(pinocchio::program_error::ProgramError::InvalidInstructionData),
        }
    }
}
