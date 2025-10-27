#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use litesvm::LiteSVM;
    use litesvm_token::{
        spl_token::{
            self,
            solana_program::{msg, rent::Rent, sysvar::SysvarId},
        },
        CreateAssociatedTokenAccount, CreateMint, MintTo,
    };

    use litesvm_token::spl_token::solana_program::clock::Clock;
    use solana_instruction::{AccountMeta, Instruction};
    use solana_keypair::Keypair;
    use solana_message::Message;
    use solana_native_token::LAMPORTS_PER_SOL;
    use solana_pubkey::Pubkey;
    use solana_sdk_ids::system_program;
    use solana_signer::Signer;
    use solana_transaction::Transaction;

    use crate::{
        instructions::{ContribteData, InitializeFundraiserData},
        state::{Contributor, Fundraiser},
    };

    const PROGRAM_ID: Pubkey = Pubkey::new_from_array(crate::ID);
    const ASSOCIATED_TOKEN_PROGRAM_ID: &str = "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL";
    const TOKEN_PROGRAM_ID: Pubkey = spl_token::ID;

    fn program_id() -> Pubkey {
        Pubkey::from(crate::ID)
    }

    fn setup() -> (LiteSVM, Keypair, Keypair) {
        let mut svm = LiteSVM::new();

        let creator = Keypair::new();

        let contributor = Keypair::new();

        svm.airdrop(&creator.pubkey(), 10 * LAMPORTS_PER_SOL)
            .expect("Airdrop failed for creator");

        svm.airdrop(&contributor.pubkey(), 10 * LAMPORTS_PER_SOL)
            .expect("Airdrop failed for contributor");

        // Load program SO file
        msg!("The path is!! {}", env!("CARGO_MANIFEST_DIR"));
        let so_path = PathBuf::from("target/sbpf-solana-solana/release/pinocchio_fundraiser.so");
        msg!("The path is!! {:?}", so_path);

        let program_data = std::fs::read(so_path).expect("Failed to read program SO file");

        svm.add_program(program_id(), &program_data);

        (svm, creator, contributor)
    }

    #[test]
    fn test_fundraiser_flow() {
        let (mut svm, creator, contributor) = setup();

        let mint = CreateMint::new(&mut svm, &creator)
            .decimals(6)
            .authority(&creator.pubkey())
            .send()
            .unwrap();

        msg!("Mint created : {}", mint);

        let fundraiser_pda = Pubkey::find_program_address(
            &[Fundraiser::SEED.as_bytes(), creator.pubkey().as_ref()],
            &PROGRAM_ID,
        );
        msg!("Fundraiser PDA: {}\n", fundraiser_pda.0);

        let vault_ata = CreateAssociatedTokenAccount::new(&mut svm, &creator, &mint)
            .owner(&fundraiser_pda.0)
            .send()
            .unwrap();
        msg!("Vault ATA: {}\n", vault_ata);

        let goal_amount: u64 = 100_000_000;

        let data = InitializeFundraiserData {
            goal_amount: goal_amount,
            deadline: 5, // in days
        };

        let initialize_fundraiser_data = [
            vec![crate::instructions::FundraiserInstructions::Initialize as u8],
            data.to_bytes(),
        ]
        .concat();

        let associated_token_program = ASSOCIATED_TOKEN_PROGRAM_ID.parse::<Pubkey>().unwrap();

        let initialize_fundraiser_ix = Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(creator.pubkey(), true),
                AccountMeta::new(mint, false),
                AccountMeta::new(fundraiser_pda.0, false),
                AccountMeta::new(vault_ata, false),
                AccountMeta::new(system_program::ID, false),
                AccountMeta::new(TOKEN_PROGRAM_ID, false),
                AccountMeta::new(associated_token_program, false),
                AccountMeta::new(Rent::id(), false),
            ],

            data: initialize_fundraiser_data,
        };

        let message = Message::new(&[initialize_fundraiser_ix], Some(&creator.pubkey()));

        let transaction = Transaction::new(&[&creator], message, svm.latest_blockhash());

        let tx = svm.send_transaction(transaction).unwrap();

        msg!("\n\nInitialize fundraiser transaction successfull");
        msg!("CUs Consumed: {}", tx.compute_units_consumed);

        let fundraiser_pda_info = svm.get_account(&fundraiser_pda.0).unwrap();

        let data = bytemuck::try_from_bytes::<crate::state::Fundraiser>(&fundraiser_pda_info.data)
            .unwrap();

        assert!(data.goal_amount == goal_amount, "Goal amount should match");
        assert!(data.amount_raised == 0, "amount raised should match");
        assert!(
            Pubkey::new_from_array(data.creator) == creator.pubkey(),
            "creator should match"
        );
        assert!(
            Pubkey::new_from_array(data.mint) == mint,
            "Mint should match"
        );

        assert!(data.bump == fundraiser_pda.1, "bump should match");

        // --------------CONTRIBUTE----------------

        let contributor_pda = Pubkey::find_program_address(
            &[Contributor::SEED.as_bytes(), contributor.pubkey().as_ref()],
            &PROGRAM_ID,
        );
        msg!("contributor PDA: {}\n", contributor_pda.0);

        let contributor_ata = CreateAssociatedTokenAccount::new(&mut svm, &contributor, &mint)
            .owner(&contributor.pubkey())
            .send()
            .unwrap();

        msg!("Contributor ATA : {}", contributor_ata);

        let contribution_amount: u64 = 100_000_000; //change this to less than the goal amount (something like 90_000_000 - 90 tokens) for refund tx to run fine

        // minting 100 tokens to contributor so they can contribute
        MintTo::new(&mut svm, &creator, &mint, &contributor_ata, 100_000_000)
            .send()
            .unwrap();

        let data = ContribteData {
            amount: contribution_amount,
        };

        let contribute_data = [
            vec![crate::instructions::FundraiserInstructions::Contribute as u8],
            data.to_bytes(),
        ]
        .concat();

        let contribute_ix = Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(creator.pubkey(), false),
                AccountMeta::new(contributor.pubkey(), true),
                AccountMeta::new(mint, false),
                AccountMeta::new(fundraiser_pda.0, false),
                AccountMeta::new(vault_ata, false),
                AccountMeta::new(contributor_ata, false),
                AccountMeta::new(contributor_pda.0, false),
                AccountMeta::new(system_program::ID, false),
                AccountMeta::new(TOKEN_PROGRAM_ID, false),
                AccountMeta::new(associated_token_program, false),
                AccountMeta::new(Rent::id(), false),
            ],

            data: contribute_data,
        };

        let message = Message::new(&[contribute_ix], Some(&contributor.pubkey()));

        let transaction = Transaction::new(&[&contributor], message, svm.latest_blockhash());

        let tx = svm.send_transaction(transaction).unwrap();

        msg!("\n\n Contribute transaction successfull");
        msg!("CUs Consumed: {}", tx.compute_units_consumed);

        let contributor_pda_info = svm.get_account(&contributor_pda.0).unwrap();

        let data =
            bytemuck::try_from_bytes::<crate::state::Contributor>(&contributor_pda_info.data)
                .unwrap();

        assert!(
            data.amount == contribution_amount,
            "Contribution amount should match"
        );

        let fundraiser_pda_info = svm.get_account(&fundraiser_pda.0).unwrap();

        let data = bytemuck::try_from_bytes::<crate::state::Fundraiser>(&fundraiser_pda_info.data)
            .unwrap();

        assert!(
            data.amount_raised == contribution_amount,
            "amount raised should match"
        );

        let vault_ata_info = svm.get_account(&vault_ata).unwrap();

        let amount_bytes: [u8; 8] = vault_ata_info.data[64..72].try_into().unwrap();

        let vault_balance = u64::from_le_bytes(amount_bytes);

        pinocchio_log::log!("Vault balance : {}", vault_balance);

        assert!(
            vault_balance >= contribution_amount,
            "Vault balance should have changed"
        );

        // ----- REFUND ------------------------- // COMMENT THIS REFUND TX FOR THE CLAIM TOKENS TX TO RUN

        // let mut clock = svm.get_sysvar::<Clock>();

        // clock.unix_timestamp += 500000; //more than 5 days

        // svm.set_sysvar::<Clock>(&clock);

        // let current_slot = svm.get_sysvar::<Clock>().slot;

        // svm.warp_to_slot(current_slot);

        // let refund_data = [
        //     vec![crate::instructions::FundraiserInstructions::Refund as u8],
        //     vec![],
        // ]
        // .concat();

        // let refund_ix = Instruction {
        //     program_id: PROGRAM_ID,
        //     accounts: vec![
        //         AccountMeta::new(creator.pubkey(), true),
        //         AccountMeta::new(contributor.pubkey(), false),
        //         AccountMeta::new(mint, false),
        //         AccountMeta::new(fundraiser_pda.0, false),
        //         AccountMeta::new(vault_ata, false),
        //         AccountMeta::new(contributor_ata, false),
        //         AccountMeta::new(contributor_pda.0, false),
        //         AccountMeta::new(system_program::ID, false),
        //         AccountMeta::new(TOKEN_PROGRAM_ID, false),
        //         AccountMeta::new(associated_token_program, false),
        //         AccountMeta::new(Rent::id(), false),
        //     ],

        //     data: refund_data,
        // };

        // let message = Message::new(&[refund_ix], Some(&creator.pubkey()));

        // let transaction = Transaction::new(&[&creator], message, svm.latest_blockhash());

        // let tx = svm.send_transaction(transaction).unwrap();

        // msg!("\n\n Refund transaction successfull");
        // msg!("CUs Consumed: {}", tx.compute_units_consumed);

        // let vault_ata_info = svm.get_account(&vault_ata).unwrap();

        // let amount_bytes: [u8; 8] = vault_ata_info.data[64..72].try_into().unwrap();

        // let vault_balance = u64::from_le_bytes(amount_bytes);

        // pinocchio_log::log!("Vault balance : {}", vault_balance);

        // let contributor_ata_info = svm.get_account(&contributor_ata).unwrap();

        // let amount_bytes: [u8; 8] = contributor_ata_info.data[64..72].try_into().unwrap();

        // let contributor_balance = u64::from_le_bytes(amount_bytes);

        // pinocchio_log::log!("Contributor ATA balance : {}", contributor_balance);

        // assert!(
        //     contributor_balance == 100_000_000,
        //     "Contributor ata balance should have increased"
        // );

        // ----CLAIM TOKENS ----------------------

        let mut clock = svm.get_sysvar::<Clock>();

        clock.unix_timestamp += 600000; //more than 5 days

        svm.set_sysvar::<Clock>(&clock);

        let current_slot = svm.get_sysvar::<Clock>().slot;

        svm.warp_to_slot(current_slot + 10);

        let creator_ata = CreateAssociatedTokenAccount::new(&mut svm, &creator, &mint)
            .owner(&creator.pubkey())
            .send()
            .unwrap();

        msg!("creator ATA: {}\n", creator_ata);

        let claim_tokens_data = [
            vec![crate::instructions::FundraiserInstructions::ClaimTokens as u8],
            vec![],
        ]
        .concat();

        let claim_tokens_ix = Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(creator.pubkey(), true),
                AccountMeta::new(mint, false),
                AccountMeta::new(fundraiser_pda.0, false),
                AccountMeta::new(vault_ata, false),
                AccountMeta::new(creator_ata, false),
                AccountMeta::new(system_program::ID, false),
                AccountMeta::new(TOKEN_PROGRAM_ID, false),
                AccountMeta::new(associated_token_program, false),
                AccountMeta::new(Rent::id(), false),
            ],

            data: claim_tokens_data,
        };

        let message = Message::new(&[claim_tokens_ix], Some(&creator.pubkey()));

        let transaction = Transaction::new(&[&creator], message, svm.latest_blockhash());

        let tx = svm.send_transaction(transaction).unwrap();

        msg!("\n\n Claim tokens transaction successfull");
        msg!("CUs Consumed: {}", tx.compute_units_consumed);

        let creator_ata_info = svm.get_account(&creator_ata).unwrap();
        let amount_bytes: [u8; 8] = creator_ata_info.data[64..72].try_into().unwrap();
        let creator_ata_balance = u64::from_le_bytes(amount_bytes);

        let vault_account_info = svm.get_account(&vault_ata).unwrap();

        assert!(
            creator_ata_balance == contribution_amount,
            "contribution amount and creator ata balance should match"
        );
        assert!(
            vault_account_info.data.len() == 0,
            "vault data len should be zero "
        )
    }
}
