pub struct SubResult<T> {
    pub result: T,
    pub c: bool,
    pub v: bool,
    pub z: bool,
    pub n: bool,
    pub x: bool,
}
type SubResult8 = SubResult<u8>;
type SubResult16 = SubResult<u16>;
type SubResult32 = SubResult<u32>;

pub struct AddResult<T> {
    pub result: T,
    pub c: bool,
    pub v: bool,
    pub z: bool,
    pub n: bool,
    pub x: bool,
}
type AddResult8 = AddResult<u8>;
type AddResult16 = AddResult<u16>;
type AddResult32 = AddResult<u32>;

pub fn sub_8(dst: u8, src: u8) -> SubResult8 {
    let (result, borrow) = dst.overflowing_sub(src);
    let overflow = ((dst ^ src) & (dst ^ result) & 0x80) != 0;

    let n = (result & 0x80) != 0;
    let z = result == 0;
    let c = borrow;
    let x = borrow;
    let v = overflow;

    SubResult8 {
        result,
        c,
        v,
        z,
        n,
        x,
    }
}

pub fn sub_16(dst: u16, src: u16) -> SubResult16 {
    let (result, borrow) = dst.overflowing_sub(src);
    let overflow = ((dst ^ src) & (dst ^ result) & 0x8000) != 0;

    let n = (result & 0x8000) != 0;
    let z = result == 0;
    let c = borrow;
    let x = borrow;
    let v = overflow;
    SubResult16 {
        result,
        c,
        v,
        z,
        n,
        x,
    }
}

pub fn sub_32(dst: u32, src: u32) -> SubResult32 {
    let (result, borrow) = dst.overflowing_sub(src);
    let overflow = ((dst ^ src) & (dst ^ result) & 0x80000000) != 0;

    let n = (result & 0x80000000) != 0;
    let z = result == 0;
    let c = borrow;
    let x = borrow;
    let v = overflow;
    SubResult32 {
        result,
        c,
        v,
        z,
        n,
        x,
    }
}

pub fn add_8(dst: u8, src: u8) -> AddResult8 {
    let (result, carry) = dst.overflowing_add(src);
    let overflow = ((!(dst ^ src)) & (dst ^ result) & 0x80) != 0;

    let n = (result & 0x80) != 0;
    let z = result == 0;
    let c = carry;
    let x = carry;
    let v = overflow;

    AddResult8 {
        result,
        c,
        v,
        z,
        n,
        x,
    }
}

pub fn add_16(dst: u16, src: u16) -> AddResult16 {
    let (result, carry) = dst.overflowing_add(src);
    let overflow = ((!(dst ^ src)) & (dst ^ result) & 0x8000) != 0;

    let n = (result & 0x8000) != 0;
    let z = result == 0;
    let c = carry;
    let x = carry;
    let v = overflow;
    AddResult16 {
        result,
        c,
        v,
        z,
        n,
        x,
    }
}

pub fn add_32(dst: u32, src: u32) -> AddResult32 {
    let (result, carry) = dst.overflowing_add(src);
    let overflow = ((!(dst ^ src)) & (dst ^ result) & 0x80000000) != 0;

    let n = (result & 0x80000000) != 0;
    let z = result == 0;
    let c = carry;
    let x = carry;
    let v = overflow;
    AddResult32 {
        result,
        c,
        v,
        z,
        n,
        x,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_8_sets_v_without_c_for_pos_plus_pos_to_neg() {
        let r = add_8(0x7F, 0x01);
        assert_eq!(r.result, 0x80);
        assert!(r.n);
        assert!(!r.z);
        assert!(r.v);
        assert!(!r.c);
        assert!(!r.x);
    }

    #[test]
    fn add_8_sets_c_without_v_for_wraparound() {
        let r = add_8(0xFF, 0x01);
        assert_eq!(r.result, 0x00);
        assert!(!r.n);
        assert!(r.z);
        assert!(!r.v);
        assert!(r.c);
        assert!(r.x);
    }

    #[test]
    fn add_16_sets_v_without_c_for_pos_plus_pos_to_neg() {
        let r = add_16(0x7FFF, 0x0001);
        assert_eq!(r.result, 0x8000);
        assert!(r.n);
        assert!(!r.z);
        assert!(r.v);
        assert!(!r.c);
        assert!(!r.x);
    }

    #[test]
    fn add_32_sets_c_without_v_for_wraparound() {
        let r = add_32(0xFFFF_FFFF, 0x0000_0001);
        assert_eq!(r.result, 0x0000_0000);
        assert!(!r.n);
        assert!(r.z);
        assert!(!r.v);
        assert!(r.c);
        assert!(r.x);
    }
}
