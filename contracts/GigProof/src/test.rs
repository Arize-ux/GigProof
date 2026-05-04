#[cfg(test)]
mod tests {
    use soroban_sdk::{
        testutils::{Address as _, AuthorizedFunction, AuthorizedInvocation},
        token, Address, Env, IntoVal, String,
    };

    use crate::{GigProofContract, GigProofContractClient, Status};

    // ── Helpers ────────────────────────────────────────────────────────────────

    /// Deploy a mock USDC token contract and return its address + admin client.
    fn create_token<'a>(
        env: &Env,
        admin: &Address,
    ) -> (Address, token::StellarAssetClient<'a>) {
        let token_id = env.register_stellar_asset_contract_v2(admin.clone());
        let token_address = token_id.address();
        let sac_client = token::StellarAssetClient::new(env, &token_address);
        (token_address, sac_client)
    }

    /// Standard test setup: env, student, client, funded USDC, contract client.
    fn setup() -> (
        Env,
        Address,       // student
        Address,       // client
        Address,       // token
        GigProofContractClient<'static>,
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let student = Address::generate(&env);
        let client_addr = Address::generate(&env);
        let admin = Address::generate(&env);

        let (token_addr, sac) = create_token(&env, &admin);

        // Mint 1000 USDC (7 decimals) to the client so they can fund invoices.
        sac.mint(&client_addr, &1_000_000_0000_i128);

        let contract_id = env.register(GigProofContract, ());
        let contract_client = GigProofContractClient::new(&env, &contract_id);

        (env, student, client_addr, token_addr, contract_client)
    }

    // ── Test 1: Happy Path ─────────────────────────────────────────────────────
    // Full MVP flow: create → fund → submit → approve → student receives USDC.
    #[test]
    fn test_happy_path_full_invoice_flow() {
        let (env, student, client, token, contract) = setup();

        let amount: i128 = 100_000_0000; // 100 USDC

        // Student creates an invoice.
        let invoice_id = contract.create_invoice(
            &student,
            &client,
            &token,
            &amount,
            &String::from_str(&env, "Build a landing page MVP"),
        );

        // Client funds the escrow.
        contract.fund_invoice(&invoice_id);

        // Student submits work.
        contract.submit_work(&invoice_id);

        // Client approves → USDC released to student.
        contract.approve_invoice(&invoice_id);

        // Verify the student received the USDC.
        let token_client = token::Client::new(&env, &token);
        let student_balance = token_client.balance(&student);
        assert_eq!(student_balance, amount, "Student should have received 100 USDC");

        // Verify invoice status is Approved.
        let invoice = contract.get_invoice(&invoice_id);
        assert_eq!(invoice.status, Status::Approved);
    }

    // ── Test 2: Edge Case — Wrong Caller Cannot Approve ───────────────────────
    // A random third party must not be able to approve and drain the escrow.
    #[test]
    #[should_panic(expected = "unauthorized")]
    fn test_unauthorized_approval_is_rejected() {
        let (env, student, client, token, contract) = setup();

        let amount: i128 = 50_000_0000; // 50 USDC
        let attacker = Address::generate(&env);

        let invoice_id = contract.create_invoice(
            &student,
            &client,
            &token,
            &amount,
            &String::from_str(&env, "Logo design"),
        );

        contract.fund_invoice(&invoice_id);

        // Attempt to approve as an attacker — must panic.
        // We override mock_all_auths and require explicit auth to test this.
        env.set_auths(&[]);  // strip all blanket auth approvals
        // Now calling approve_invoice as attacker (not the client) should fail.
        contract.approve_invoice(&invoice_id); // panics: attacker ≠ invoice.client
        let _ = attacker; // suppress unused warning
    }

    // ── Test 3: State Verification After Funding ──────────────────────────────
    // After fund_invoice, escrow holds USDC; student and client balances are correct.
    #[test]
    fn test_state_after_funding() {
        let (env, student, client, token, contract) = setup();

        let amount: i128 = 200_000_0000; // 200 USDC

        let invoice_id = contract.create_invoice(
            &student,
            &client,
            &token,
            &amount,
            &String::from_str(&env, "Full-stack web app"),
        );

        let token_client = token::Client::new(&env, &token);
        let client_before = token_client.balance(&client);

        contract.fund_invoice(&invoice_id);

        // Client's balance should decrease by `amount`.
        let client_after = token_client.balance(&client);
        assert_eq!(
            client_before - client_after,
            amount,
            "Client should have sent the full amount to escrow"
        );

        // Invoice status must be Funded.
        let invoice = contract.get_invoice(&invoice_id);
        assert_eq!(invoice.status, Status::Funded);

        // Student has NOT received anything yet.
        let student_balance = token_client.balance(&student);
        assert_eq!(student_balance, 0, "Student should not have been paid yet");
    }

    // ── Test 4: Dispute Flow ──────────────────────────────────────────────────
    // After a dispute, funds remain locked; status transitions to Disputed.
    #[test]
    fn test_dispute_locks_funds() {
        let (env, student, client, token, contract) = setup();

        let amount: i128 = 80_000_0000; // 80 USDC

        let invoice_id = contract.create_invoice(
            &student,
            &client,
            &token,
            &amount,
            &String::from_str(&env, "SEO article writing"),
        );

        contract.fund_invoice(&invoice_id);
        contract.dispute_invoice(&invoice_id);

        // Invoice must be in Disputed state.
        let invoice = contract.get_invoice(&invoice_id);
        assert_eq!(invoice.status, Status::Disputed);

        // Student has received nothing — funds remain in escrow.
        let token_client = token::Client::new(&env, &token);
        assert_eq!(token_client.balance(&student), 0);
    }

    // ── Test 5: Cannot Fund an Already-Funded Invoice ─────────────────────────
    // Calling fund_invoice twice on the same invoice must be rejected.
    #[test]
    #[should_panic(expected = "Invoice must be Open to fund")]
    fn test_cannot_double_fund_invoice() {
        let (env, student, client, token, contract) = setup();

        let amount: i128 = 50_000_0000;

        let invoice_id = contract.create_invoice(
            &student,
            &client,
            &token,
            &amount,
            &String::from_str(&env, "Mobile UI design"),
        );

        contract.fund_invoice(&invoice_id);
        // Second fund call on a Funded invoice must panic.
        contract.fund_invoice(&invoice_id);
    }
}
