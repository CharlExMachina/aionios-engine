pub trait Module: Default {
    fn call(&mut self, op: u32, args: Args<'_>, reply: &mut Vec<u8>);
}

pub struct Args<'a> {
    rest: &'a [u8],
}

impl<'a> Args<'a> {
    pub fn new(bytes: &'a [u8]) -> Args<'a> {
        Args { rest: bytes }
    }

    pub fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.rest.split_at_checked(n)?;
        self.rest = tail;
        Some(head)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.bytes(N)?.try_into().ok()
    }

    pub fn u8(&mut self) -> Option<u8> {
        self.array().map(u8::from_le_bytes)
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn i32(&mut self) -> Option<i32> {
        self.array().map(i32::from_le_bytes)
    }

    pub fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }

    pub fn f32(&mut self) -> Option<f32> {
        self.array().map(f32::from_le_bytes)
    }

    pub fn f64(&mut self) -> Option<f64> {
        self.array().map(f64::from_le_bytes)
    }

    pub fn rest(&self) -> &'a [u8] {
        self.rest
    }
}

#[derive(Default)]
pub struct Host<M> {
    module: M,
    input: Vec<u8>,
    output: Vec<u8>,
}

impl<M: Module> Host<M> {
    pub fn input(&mut self, len: usize) -> *mut u8 {
        self.input.clear();
        self.input.resize(len, 0);
        self.input.as_mut_ptr()
    }

    pub fn call(&mut self, op: u32) -> usize {
        self.output.clear();
        self.module
            .call(op, Args::new(&self.input), &mut self.output);
        self.input.clear();
        self.output.len()
    }

    pub fn output(&self) -> *const u8 {
        self.output.as_ptr()
    }
}

#[macro_export]
macro_rules! export {
    ($module:ty) => {
        ::std::thread_local! {
            static AION_WASM_HOST: ::std::cell::RefCell<$crate::Host<$module>> =
                ::std::cell::RefCell::new(::std::default::Default::default());
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn aion_input(len: usize) -> *mut u8 {
            AION_WASM_HOST.with_borrow_mut(|host| host.input(len))
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn aion_call(op: u32) -> usize {
            AION_WASM_HOST.with_borrow_mut(|host| host.call(op))
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn aion_output() -> *const u8 {
            AION_WASM_HOST.with_borrow(|host| host.output())
        }
    };
}
