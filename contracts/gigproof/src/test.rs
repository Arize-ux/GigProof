#[cfg(test)]
mod tests {
    use soroban_sdk::{token, Address, Env, String};

    use crate::{GigProofContract, GigProofContractClient, Status};

    // ── Helpers ────────────────────────────────────────────────────────────────

    fn create_token<'a>(
        env: &'a Env,
        admin: &Address,
    ) -> (Address, token::StellarAssetClient<'a>) {
        let contract = env.register_stellar_asset_contract_v2(admin.clone());
        let addr = contract.address();
        let sac = token::StellarAssetClient::new(env, &addr);
        (addr, sac)
    }

    /// Standard setup: env with blanket auth, a student, a client with
    /// 1 000 USDC minted, and a deployed GigProof contract.
    fn setup() -> (
        Env,
        Address,                        // student
        Address,                        // client
        Address,                        // usdc token
        GigProofContractClient<'static>,
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let student = Address::generate(&env);
        let client = Address::generate(&env);

        let (token_addr, sac) = create_token(&env, &admin);
        // Mint 1 000 USDC (7 decimals) to the client.
        sac.mint(&client, &1_000_000_0000_i128);

        let cid = env.register(GigProofContract, ());
        let cc = GigProofContractClient::new(&env, &cid);

        (env, student, client, token_addr, cc)
    }

    // ── Test 1: Happy path — full MVP flow ────────────────────────────────────
    // create → fund → submit → approve → student holds USDC, status = Approved
    #[test]
    fn test_happy_path_full_invoice_flow() {
        let (env, student, client, token, contract) = setup();
        let amount: i128 = 100_000_0000; // 100 USDC

        let id = contract.create_invoice(
            &student,
            &client,
            &token,
            &amount,
            &String::from_str(&env, "Build a landing page MVP"),
        );

        contract.fund_invoice(&id);
        contract.submit_work(&id);
        contract.approve_invoice(&id);

        // Student must have received the full amount.
        let balance = token::Client::new(&env, &token).balance(&student);
        assert_eq!(balance, amount, "Student should hold 100 USDC after approval");

        // Invoice status must be Approved.
        assert_eq!(contract.get_invoice(&id).status, Status::Approved);
    }

    // ── Test 2: Edge case — wrong caller cannot approve ───────────────────────
    // A third party must NOT be able to trigger fund release.
    #[test]
    #[should_panic]
    fn test_unauthorized_address_cannot_approve() {
        let (env, student, client, token, contract) = setup();
        let _attacker = Address::generate(&env);

        let id = contract.create_invoice(
            &student,
            &client,
            &token,
            &50_000_0000_i128,
            &String::from_str(&env, "Logo design"),
        );
        contract.fund_invoice(&id);

        // Remove blanket auth so the next call must present real credentials.
        // approve_invoice checks invoice.client.require_auth() — attacker ≠ client.
        env.set_auths(&[]);
        // This must panic: attacker is not the client recorded in the invoice.
        contract.approve_invoice(&id);
    }

    // ── Test 3: State verification after funding ──────────────────────────────
    // Client balance decreases by amount; invoice is Funded; student has nothing.
    #[test]
    fn test_state_after_funding() {
        let (env, student, client, token, contract) = setup();
        let amount: i128 = 200_000_0000; // 200 USDC

        let id = contract.create_invoice(
            &student,
            &client,
            &token,
            &amount,
            &String::from_str(&env, "Full-stack web app"),
        );

        let tok = token::Client::new(&env, &token);
        let before = tok.balance(&client);
        contract.fund_invoice(&id);
        let after = tok.balance(&client);

        // Client sent exactly `amount` to escrow.
        assert_eq!(before - after, amount);
        // Invoice is now Funded.
        assert_eq!(contract.get_invoice(&id).status, Status::Funded);
        // Student has received nothing yet.
        assert_eq!(tok.balance(&student), 0);
    }

    // ── Test 4: Dispute flow — funds stay locked ──────────────────────────────
    // After dispute_invoice the status is Disputed and the student gets nothing.
    #[test]
    fn test_dispute_locks_funds() {
        let (env, student, client, token, contract) = setup();
        let amount: i128 = 80_000_0000;

        let id = contract.create_invoice(
            &student,
            &client,
            &token,
            &amount,
            &String::from_str(&env, "SEO article writing"),
        );

        contract.fund_invoice(&id);
        contract.dispute_invoice(&id);

        assert_eq!(contract.get_invoice(&id).status, Status::Disputed);
        assert_eq!(token::Client::new(&env, &token).balance(&student), 0);
    }

    // ── Test 5: Cannot double-fund an already-Funded invoice ─────────────────
    // Calling fund_invoice a second time must panic with a clear message.
    #[test]
    #[should_panic(expected = "Invoice must be Open to fund")]
    fn test_cannot_double_fund_invoice() {
        let (env, student, client, token, contract) = setup();

        let id = contract.create_invoice(
            &student,
            &client,
            &token,
            &50_000_0000_i128,
            &String::from_str(&env, "Mobile UI design"),
        );

        contract.fund_invoice(&id);
        // Second call on a Funded invoice must panic.
        contract.fund_invoice(&id);
    }
}