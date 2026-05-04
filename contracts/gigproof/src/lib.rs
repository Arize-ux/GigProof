#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short, token, Address, Env, String,
};

// ─── Storage Keys ─────────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Invoice(u64), // invoice_id → Invoice
    NextId,       // monotonic counter
}

// ─── Invoice Status ───────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    Open,     // created, awaiting client funding
    Funded,   // client locked USDC into the contract
    Approved, // client approved; USDC released to student
    Disputed, // client raised a dispute; funds locked
}

// ─── Invoice Data ─────────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone)]
pub struct Invoice {
    pub invoice_id: u64,
    pub student: Address,    // freelancer / student wallet
    pub client: Address,     // client wallet
    pub token: Address,      // USDC token contract
    pub amount: i128,        // amount in token's smallest unit
    pub description: String, // milestone description agreed by both parties
    pub status: Status,
}

// ─── Contract ─────────────────────────────────────────────────────────────────

#[contract]
pub struct GigProofContract;

#[contractimpl]
impl GigProofContract {
    /// Student creates a new invoice specifying the client, USDC token,
    /// amount, and a description of the work milestone.
    /// Returns the auto-incremented invoice_id.
    pub fn create_invoice(
        env: Env,
        student: Address,
        client: Address,
        token: Address,
        amount: i128,
        description: String,
    ) -> u64 {
        // Student must sign — they are the initiating party.
        student.require_auth();

        assert!(amount > 0, "Amount must be positive");

        // Auto-increment invoice counter.
        let invoice_id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextId)
            .unwrap_or(0u64);

        env.storage()
            .instance()
            .set(&DataKey::NextId, &(invoice_id + 1));

        let invoice = Invoice {
            invoice_id,
            student: student.clone(),
            client,
            token,
            amount,
            description,
            status: Status::Open,
        };

        env.storage()
            .instance()
            .set(&DataKey::Invoice(invoice_id), &invoice);

        // Emit event for indexers / front-end listeners.
        env.events().publish(
            (symbol_short!("created"), invoice_id),
            (student, amount),
        );

        invoice_id
    }

    /// Client funds the escrow by transferring USDC from their wallet
    /// into this contract. Invoice must still be Open.
    pub fn fund_invoice(env: Env, invoice_id: u64) {
        let mut invoice: Invoice = env
            .storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found");

        // Only the designated client may fund.
        invoice.client.require_auth();

        assert!(
            invoice.status == Status::Open,
            "Invoice must be Open to fund"
        );

        // Pull USDC from the client wallet into this contract (escrow hold).
        let token_client = token::Client::new(&env, &invoice.token);
        token_client.transfer(
            &invoice.client,
            &env.current_contract_address(),
            &invoice.amount,
        );

        invoice.status = Status::Funded;
        env.storage()
            .instance()
            .set(&DataKey::Invoice(invoice_id), &invoice);

        env.events().publish(
            (symbol_short!("funded"), invoice_id),
            invoice.client.clone(),
        );
    }

    /// Student calls this to signal that the milestone deliverable is ready.
    /// No on-chain funds move here — it triggers a UI notification to the client.
    pub fn submit_work(env: Env, invoice_id: u64) {
        let invoice: Invoice = env
            .storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found");

        // Only the student who owns the invoice may mark work as done.
        invoice.student.require_auth();

        assert!(
            invoice.status == Status::Funded,
            "Invoice must be Funded before submitting work"
        );

        // Emit only — the client's app listens and opens a review UI.
        env.events().publish(
            (symbol_short!("submitted"), invoice_id),
            (),
        );
    }

    /// ★ Core MVP transaction ★
    /// Client approves the milestone. USDC is released from escrow to the
    /// student instantly. This is the key on-chain action GigProof demos.
    pub fn approve_invoice(env: Env, invoice_id: u64) {
        let mut invoice: Invoice = env
            .storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found");

        // Only the client who funded may approve.
        invoice.client.require_auth();

        assert!(
            invoice.status == Status::Funded,
            "Invoice must be Funded to approve"
        );

        // Transfer USDC from escrow contract → student wallet.
        let token_client = token::Client::new(&env, &invoice.token);
        token_client.transfer(
            &env.current_contract_address(),
            &invoice.student,
            &invoice.amount,
        );

        invoice.status = Status::Approved;
        env.storage()
            .instance()
            .set(&DataKey::Invoice(invoice_id), &invoice);

        env.events().publish(
            (symbol_short!("approved"), invoice_id),
            invoice.amount,
        );
    }

    /// Client flags a dispute instead of approving.
    /// Funds remain locked in escrow until arbitration resolves the invoice.
    pub fn dispute_invoice(env: Env, invoice_id: u64) {
        let mut invoice: Invoice = env
            .storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found");

        invoice.client.require_auth();

        assert!(
            invoice.status == Status::Funded,
            "Invoice must be Funded to dispute"
        );

        invoice.status = Status::Disputed;
        env.storage()
            .instance()
            .set(&DataKey::Invoice(invoice_id), &invoice);

        env.events().publish(
            (symbol_short!("disputed"), invoice_id),
            (),
        );
    }

    /// Read-only view returning the full invoice state.
    pub fn get_invoice(env: Env, invoice_id: u64) -> Invoice {
        env.storage()
            .instance()
            .get(&DataKey::Invoice(invoice_id))
            .expect("Invoice not found")
    }
}