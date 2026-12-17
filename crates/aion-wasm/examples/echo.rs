use aion_wasm::{Args, Module};

#[derive(Default)]
struct Echo {
    calls: u32,
}

impl Module for Echo {
    fn call(&mut self, op: u32, args: Args<'_>, reply: &mut Vec<u8>) {
        self.calls += 1;
        reply.extend_from_slice(&op.to_le_bytes());
        reply.extend_from_slice(&self.calls.to_le_bytes());
        reply.extend_from_slice(args.rest());
    }
}

aion_wasm::export!(Echo);
