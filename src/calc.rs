//! A small calculator for the launcher: + - * / % ^, parentheses,
//! functions (sqrt, sin, ln, ...) and constants (pi, e, tau).

/// Evaluates `input` if it looks like math. Plain numbers and words return None.
pub fn eval(input: &str) -> Option<f64> {
    let mut p = Parser { s: input.trim().as_bytes(), i: 0, math: false };
    if p.s.is_empty() {
        return None;
    }
    let v = p.expr()?;
    p.ws();
    (p.i == p.s.len() && p.math && v.is_finite()).then_some(v)
}

/// Formats a result for display and copying: no float noise, no trailing zeros.
pub fn format(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    /// Set once an operator, function or constant is seen.
    math: bool,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        loop {
            if self.eat(b'+') {
                v += self.term()?;
            } else if self.eat(b'-') {
                v -= self.term()?;
            } else {
                return Some(v);
            }
            self.math = true;
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        loop {
            if self.eat(b'*') || self.eat(b'x') {
                v *= self.power()?;
            } else if self.eat(b'/') {
                v /= self.power()?;
            } else if self.eat(b'%') {
                v %= self.power()?;
            } else {
                return Some(v);
            }
            self.math = true;
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.eat(b'^') || self.eat_str("**") {
            self.math = true;
            return Some(base.powf(self.power()?));
        }
        Some(base)
    }

    fn eat_str(&mut self, t: &str) -> bool {
        self.ws();
        if self.s[self.i..].starts_with(t.as_bytes()) {
            self.i += t.len();
            true
        } else {
            false
        }
    }

    fn unary(&mut self) -> Option<f64> {
        if self.eat(b'-') {
            return Some(-self.unary()?);
        }
        if self.eat(b'+') {
            return self.unary();
        }
        self.primary()
    }

    fn primary(&mut self) -> Option<f64> {
        self.ws();
        if self.eat(b'(') {
            let v = self.expr()?;
            return self.eat(b')').then_some(v);
        }
        let start = self.i;
        let c = *self.s.get(self.i)?;
        if c.is_ascii_digit() || c == b'.' {
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'.' || *c == b'_') {
                self.i += 1;
            }
            let text: String = std::str::from_utf8(&self.s[start..self.i]).ok()?.replace('_', "");
            return text.parse().ok();
        }
        if c.is_ascii_alphabetic() {
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric()) {
                self.i += 1;
            }
            let name = std::str::from_utf8(&self.s[start..self.i]).ok()?.to_ascii_lowercase();
            self.math = true;
            match name.as_str() {
                "pi" => return Some(std::f64::consts::PI),
                "tau" => return Some(std::f64::consts::TAU),
                "e" => return Some(std::f64::consts::E),
                _ => {}
            }
            if !self.eat(b'(') {
                return None;
            }
            let a = self.expr()?;
            if !self.eat(b')') {
                return None;
            }
            return Some(match name.as_str() {
                "sqrt" => a.sqrt(),
                "abs" => a.abs(),
                "sin" => a.sin(),
                "cos" => a.cos(),
                "tan" => a.tan(),
                "asin" => a.asin(),
                "acos" => a.acos(),
                "atan" => a.atan(),
                "ln" => a.ln(),
                "log" => a.log10(),
                "log2" => a.log2(),
                "exp" => a.exp(),
                "floor" => a.floor(),
                "ceil" => a.ceil(),
                "round" => a.round(),
                _ => return None,
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        assert_eq!(eval("2+2"), Some(4.0));
        assert_eq!(eval("7/2"), Some(3.5));
        assert_eq!(eval("2 + 3 * 4"), Some(14.0));
        assert_eq!(eval("(2 + 3) * 4"), Some(20.0));
        assert_eq!(eval("2^3^2"), Some(512.0));
        assert_eq!(eval("-3 + 5"), Some(2.0));
        assert_eq!(eval("10 % 4"), Some(2.0));
        assert_eq!(eval("1_000 * 3"), Some(3000.0));
        assert_eq!(eval("3x4"), Some(12.0));
        assert_eq!(eval("sqrt(16) + abs(-2)"), Some(6.0));
        assert!((eval("2*pi").unwrap() - std::f64::consts::TAU).abs() < 1e-12);
    }

    #[test]
    fn not_math() {
        assert_eq!(eval("42"), None);
        assert_eq!(eval("safari"), None);
        assert_eq!(eval("x"), None);
        assert_eq!(eval("2 +"), None);
        assert_eq!(eval("1/0"), None);
        assert_eq!(eval(""), None);
        assert_eq!(eval("hello(2)"), None);
    }

    #[test]
    fn formatting() {
        assert_eq!(format(4.0), "4");
        assert_eq!(format(3.5), "3.5");
        assert_eq!(format(0.1 + 0.2), "0.3");
        assert_eq!(format(-2.0), "-2");
    }
}
