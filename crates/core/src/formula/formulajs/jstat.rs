//! Vorbild: jStat 1.9 (jstat/dist/jstat.js), soweit von @formulajs/formulajs benutzt.
//! Algorithmen und Konstanten woertlich uebernommen.

use std::f64::consts::PI;

/// `jStat.sum` (rueckwaerts summiert)
pub fn sum(arr: &[f64]) -> f64 {
    let mut s = 0.0;
    for x in arr.iter().rev() {
        s += x;
    }
    s
}

pub fn mean(arr: &[f64]) -> f64 {
    sum(arr) / arr.len() as f64
}

pub fn sumsqerr(arr: &[f64]) -> f64 {
    let m = mean(arr);
    let mut s = 0.0;
    for x in arr.iter().rev() {
        let t = x - m;
        s += t * t;
    }
    s
}

pub fn variance(arr: &[f64], flag: bool) -> f64 {
    sumsqerr(arr) / (arr.len() as f64 - if flag { 1.0 } else { 0.0 })
}

pub fn stdev(arr: &[f64], flag: bool) -> f64 {
    variance(arr, flag).sqrt()
}

pub fn geomean(arr: &[f64]) -> f64 {
    let logs: Vec<f64> = arr.iter().map(|x| x.ln()).collect();
    mean(&logs).exp()
}

pub fn median(arr: &[f64]) -> f64 {
    let len = arr.len();
    let mut a = arr.to_vec();
    super::sort_asc(&mut a);
    if len == 0 {
        return f64::NAN;
    }
    if len & 1 == 0 {
        (a[len / 2 - 1] + a[len / 2]) / 2.0
    } else {
        a[len / 2]
    }
}

pub fn covariance(a1: &[f64], a2: &[f64]) -> f64 {
    let u = mean(a1);
    let v = mean(a2);
    let sq: Vec<f64> = (0..a1.len()).map(|i| (a1[i] - u) * (a2.get(i).copied().unwrap_or(f64::NAN) - v)).collect();
    sum(&sq) / (a1.len() as f64 - 1.0)
}

pub fn corrcoeff(a1: &[f64], a2: &[f64]) -> f64 {
    covariance(a1, a2) / stdev(a1, true) / stdev(a2, true)
}

pub fn gammaln(x: f64) -> f64 {
    let cof = [76.18009172947146, -86.50532032941677, 24.01409824083091, -1.231739572450155, 0.1208650973866179e-2, -0.5395239384953e-5];
    let mut ser = 1.000000000190015;
    let xx = x;
    let mut y = x;
    let mut tmp = x + 5.5;
    tmp -= (xx + 0.5) * tmp.ln();
    for c in cof {
        y += 1.0;
        ser += c / y;
    }
    (2.5066282746310005 * ser / xx).ln() - tmp
}

pub fn gammafn(x: f64) -> f64 {
    let p = [-1.716185138865495, 24.76565080557592, -379.80425647094563, 629.3311553128184, 866.9662027904133, -31451.272968848367, -36144.413418691176, 66456.14382024054];
    let q = [-30.8402300119739, 315.35062697960416, -1015.1563674902192, -3107.771671572311, 22538.118420980151, 4755.8462775278811, -134659.9598649693, -115132.2596755535];
    let mut fact = 0.0;
    let mut n: i64 = 0;
    let mut xden = 0.0;
    let mut xnum = 0.0;
    let mut y = x;
    if x > 171.6243769536076 {
        return f64::INFINITY;
    }
    if y <= 0.0 {
        let res = y % 1.0 + 3.6e-16;
        if res != 0.0 {
            let yi = y as i64 as i32; // y & 1
            fact = (if yi & 1 == 0 { 1.0 } else { -1.0 }) * PI / (PI * res).sin();
            y = 1.0 - y;
        } else {
            return f64::INFINITY;
        }
    }
    let yi = y;
    let z;
    if y < 1.0 {
        z = y;
        y += 1.0;
    } else {
        n = (y as i64 as i32) as i64 - 1;
        y -= n as f64;
        z = y - 1.0;
    }
    for i in 0..8 {
        xnum = (xnum + p[i]) * z;
        xden = xden * z + q[i];
    }
    let mut res = xnum / xden + 1.0;
    if yi < y {
        res /= yi;
    } else if yi > y {
        for _ in 0..n {
            res *= y;
            y += 1.0;
        }
    }
    if fact != 0.0 {
        res = fact / res;
    }
    res
}

pub fn low_reg_gamma(a: f64, x: f64) -> f64 {
    let aln = gammaln(a);
    let mut ap = a;
    let mut sum = 1.0 / a;
    let mut del = sum;
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / 1.0e-30;
    let mut d = 1.0 / b;
    let mut h = d;
    let itmax = -(!((((if a >= 1.0 { a } else { 1.0 / a }).ln() * 8.5 + a * 0.4 + 17.0) as i64 as i32))) as i64;
    if x < 0.0 || a <= 0.0 {
        return f64::NAN;
    } else if x < a + 1.0 {
        let mut i = 1;
        while i <= itmax {
            ap += 1.0;
            del *= x / ap;
            sum += del;
            i += 1;
        }
        return sum * (-x + a * x.ln() - aln).exp();
    }
    let mut i = 1;
    while i <= itmax {
        let an = -(i as f64) * (i as f64 - a);
        b += 2.0;
        d = an * d + b;
        c = b + an / c;
        d = 1.0 / d;
        h *= d * c;
        i += 1;
    }
    1.0 - h * (-x + a * x.ln() - aln).exp()
}

pub fn factorialln(n: f64) -> f64 {
    if n < 0.0 { f64::NAN } else { gammaln(n + 1.0) }
}

pub fn factorial(n: f64) -> f64 {
    if n < 0.0 { f64::NAN } else { gammafn(n + 1.0) }
}

pub fn combination(n: f64, m: f64) -> f64 {
    if n > 170.0 || m > 170.0 {
        (factorialln(n) - factorialln(m) - factorialln(n - m)).exp()
    } else {
        (factorial(n) / factorial(m)) / factorial(n - m)
    }
}

/// `undefined` fuer x <= 0 oder y <= 0 → NaN
pub fn betafn(x: f64, y: f64) -> f64 {
    if x <= 0.0 || y <= 0.0 {
        return f64::NAN;
    }
    if x + y > 170.0 { betaln(x, y).exp() } else { gammafn(x) * gammafn(y) / gammafn(x + y) }
}

pub fn betaln(x: f64, y: f64) -> f64 {
    gammaln(x) + gammaln(y) - gammaln(x + y)
}

pub fn betacf(x: f64, a: f64, b: f64) -> f64 {
    let fpmin = 1e-30;
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < fpmin {
        d = fpmin;
    }
    d = 1.0 / d;
    let mut h = d;
    let mut m = 1.0;
    while m <= 100.0 {
        let m2 = 2.0 * m;
        let mut aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < fpmin {
            d = fpmin;
        }
        c = 1.0 + aa / c;
        if c.abs() < fpmin {
            c = fpmin;
        }
        d = 1.0 / d;
        h *= d * c;
        aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < fpmin {
            d = fpmin;
        }
        c = 1.0 + aa / c;
        if c.abs() < fpmin {
            c = fpmin;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 3e-7 {
            break;
        }
        m += 1.0;
    }
    h
}

pub fn gammapinv(p: f64, a: f64) -> f64 {
    let a1 = a - 1.0;
    let eps = 1e-8;
    let gln = gammaln(a);
    let mut x;
    let mut t;
    let mut lna1 = 0.0;
    let mut afac = 0.0;
    if p >= 1.0 {
        return 100f64.max(a + 100.0 * a.sqrt());
    }
    if p <= 0.0 {
        return 0.0;
    }
    if a > 1.0 {
        lna1 = a1.ln();
        afac = (a1 * (lna1 - 1.0) - gln).exp();
        let pp = if p < 0.5 { p } else { 1.0 - p };
        t = (-2.0 * pp.ln()).sqrt();
        x = (2.30753 + t * 0.27061) / (1.0 + t * (0.99229 + t * 0.04481)) - t;
        if p < 0.5 {
            x = -x;
        }
        x = 1e-3f64.max(a * (1.0 - 1.0 / (9.0 * a) - x / (3.0 * a.sqrt())).powi(3));
    } else {
        t = 1.0 - a * (0.253 + a * 0.12);
        if p < t {
            x = (p / t).powf(1.0 / a);
        } else {
            x = 1.0 - (1.0 - (p - t) / (1.0 - t)).ln();
        }
    }
    for _ in 0..12 {
        if x <= 0.0 {
            return 0.0;
        }
        let err = low_reg_gamma(a, x) - p;
        if a > 1.0 {
            t = afac * (-(x - a1) + a1 * (x.ln() - lna1)).exp();
        } else {
            t = (-x + a1 * x.ln() - gln).exp();
        }
        let u = err / t;
        t = u / (1.0 - 0.5 * 1f64.min(u * ((a - 1.0) / x - 1.0)));
        x -= t;
        if x <= 0.0 {
            x = 0.5 * (x + t);
        }
        if t.abs() < eps * x {
            break;
        }
    }
    x
}

pub fn erf(x: f64) -> f64 {
    let cof = [
        -1.3026537197817094, 6.4196979235649026e-1, 1.9476473204185836e-2, -9.561514786808631e-3, -9.46595344482036e-4,
        3.66839497852761e-4, 4.2523324806907e-5, -2.0278578112534e-5, -1.624290004647e-6, 1.303655835580e-6,
        1.5626441722e-8, -8.5238095915e-8, 6.529054439e-9, 5.059343495e-9, -9.91364156e-10, -2.27365122e-10,
        9.6467911e-11, 2.394038e-12, -6.886027e-12, 8.94487e-13, 3.13092e-13, -1.12708e-13, 3.81e-16, 7.106e-15,
        -1.523e-15, -9.4e-17, 1.21e-16, -2.8e-17,
    ];
    let mut x = x;
    let mut isneg = false;
    let mut d = 0.0;
    let mut dd = 0.0;
    if x < 0.0 {
        x = -x;
        isneg = true;
    }
    let t = 2.0 / (2.0 + x);
    let ty = 4.0 * t - 2.0;
    for j in (1..cof.len()).rev() {
        let tmp = d;
        d = ty * d - dd + cof[j];
        dd = tmp;
    }
    let res = t * (-x * x + 0.5 * (cof[0] + ty * d) - dd).exp();
    if isneg { res - 1.0 } else { 1.0 - res }
}

pub fn erfc(x: f64) -> f64 {
    1.0 - erf(x)
}

pub fn erfcinv(p: f64) -> f64 {
    if p >= 2.0 {
        return -100.0;
    }
    if p <= 0.0 {
        return 100.0;
    }
    let pp = if p < 1.0 { p } else { 2.0 - p };
    let t = (-2.0 * (pp / 2.0).ln()).sqrt();
    let mut x = -0.70711 * ((2.30753 + t * 0.27061) / (1.0 + t * (0.99229 + t * 0.04481)) - t);
    for _ in 0..2 {
        let err = erfc(x) - pp;
        x += err / (1.12837916709551257 * (-x * x).exp() - x * err);
    }
    if p < 1.0 { x } else { -x }
}

pub fn ibetainv(p: f64, a: f64, b: f64) -> f64 {
    let eps = 1e-8;
    let a1 = a - 1.0;
    let b1 = b - 1.0;
    let mut x;
    let mut t;
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    if a >= 1.0 && b >= 1.0 {
        let pp = if p < 0.5 { p } else { 1.0 - p };
        t = (-2.0 * pp.ln()).sqrt();
        x = (2.30753 + t * 0.27061) / (1.0 + t * (0.99229 + t * 0.04481)) - t;
        if p < 0.5 {
            x = -x;
        }
        let al = (x * x - 3.0) / 6.0;
        let h = 2.0 / (1.0 / (2.0 * a - 1.0) + 1.0 / (2.0 * b - 1.0));
        let w = (x * (al + h).sqrt() / h) - (1.0 / (2.0 * b - 1.0) - 1.0 / (2.0 * a - 1.0)) * (al + 5.0 / 6.0 - 2.0 / (3.0 * h));
        x = a / (a + b * (2.0 * w).exp());
    } else {
        let lna = (a / (a + b)).ln();
        let lnb = (b / (a + b)).ln();
        t = (a * lna).exp() / a;
        let u = (b * lnb).exp() / b;
        let w = t + u;
        if p < t / w {
            x = (a * w * p).powf(1.0 / a);
        } else {
            x = 1.0 - (b * w * (1.0 - p)).powf(1.0 / b);
        }
    }
    let afac = -gammaln(a) - gammaln(b) + gammaln(a + b);
    for j in 0..10 {
        if x == 0.0 || x == 1.0 {
            return x;
        }
        let err = ibeta(x, a, b) - p;
        t = (a1 * x.ln() + b1 * (1.0 - x).ln() + afac).exp();
        let u = err / t;
        t = u / (1.0 - 0.5 * 1f64.min(u * (a1 / x - b1 / (1.0 - x))));
        x -= t;
        if x <= 0.0 {
            x = 0.5 * (x + t);
        }
        if x >= 1.0 {
            x = 0.5 * (x + t + 1.0);
        }
        if t.abs() < eps * x && j > 0 {
            break;
        }
    }
    x
}

/// `jStat.ibeta` (`false` ausserhalb [0, 1] → 0)
pub fn ibeta(x: f64, a: f64, b: f64) -> f64 {
    let bt = if x == 0.0 || x == 1.0 {
        0.0
    } else {
        (gammaln(a + b) - gammaln(a) - gammaln(b) + a * x.ln() + b * (1.0 - x).ln()).exp()
    };
    if !(0.0..=1.0).contains(&x) {
        return 0.0;
    }
    if x < (a + 1.0) / (a + b + 2.0) {
        return bt * betacf(x, a, b) / a;
    }
    1.0 - bt * betacf(1.0 - x, b, a) / b
}

// ---------- Verteilungen ----------

pub fn beta_pdf(x: f64, alpha: f64, beta: f64) -> f64 {
    if !(0.0..=1.0).contains(&x) {
        return 0.0;
    }
    if alpha == 1.0 && beta == 1.0 {
        return 1.0;
    }
    if alpha < 512.0 && beta < 512.0 {
        (x.powf(alpha - 1.0) * (1.0 - x).powf(beta - 1.0)) / betafn(alpha, beta)
    } else {
        ((alpha - 1.0) * x.ln() + (beta - 1.0) * (1.0 - x).ln() - betaln(alpha, beta)).exp()
    }
}
pub fn beta_cdf(x: f64, alpha: f64, beta: f64) -> f64 {
    if !(0.0..=1.0).contains(&x) { (x > 1.0) as i32 as f64 } else { ibeta(x, alpha, beta) }
}

pub fn central_f_pdf(x: f64, df1: f64, df2: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    if df1 <= 2.0 {
        if x == 0.0 && df1 < 2.0 {
            return f64::INFINITY;
        }
        if x == 0.0 && df1 == 2.0 {
            return 1.0;
        }
        return (1.0 / betafn(df1 / 2.0, df2 / 2.0)) * (df1 / df2).powf(df1 / 2.0) * x.powf((df1 / 2.0) - 1.0) * (1.0 + (df1 / df2) * x).powf(-(df1 + df2) / 2.0);
    }
    let p = (df1 * x) / (df2 + x * df1);
    let q = df2 / (df2 + x * df1);
    let f = df1 * q / 2.0;
    f * binomial_pdf((df1 - 2.0) / 2.0, (df1 + df2 - 2.0) / 2.0, p)
}
pub fn central_f_cdf(x: f64, df1: f64, df2: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    ibeta((df1 * x) / (df1 * x + df2), df1 / 2.0, df2 / 2.0)
}
pub fn central_f_inv(x: f64, df1: f64, df2: f64) -> f64 {
    df2 / (df1 * (1.0 / ibetainv(x, df1 / 2.0, df2 / 2.0) - 1.0))
}

pub fn chisquare_pdf(x: f64, dof: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    if x == 0.0 && dof == 2.0 {
        0.5
    } else {
        ((dof / 2.0 - 1.0) * x.ln() - x / 2.0 - (dof / 2.0) * 2f64.ln() - gammaln(dof / 2.0)).exp()
    }
}
pub fn chisquare_cdf(x: f64, dof: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    low_reg_gamma(dof / 2.0, x / 2.0)
}
pub fn chisquare_inv(p: f64, dof: f64) -> f64 {
    2.0 * gammapinv(p, 0.5 * dof)
}

pub fn exponential_pdf(x: f64, rate: f64) -> f64 {
    if x < 0.0 { 0.0 } else { rate * (-rate * x).exp() }
}
pub fn exponential_cdf(x: f64, rate: f64) -> f64 {
    if x < 0.0 { 0.0 } else { 1.0 - (-rate * x).exp() }
}

pub fn gamma_pdf(x: f64, shape: f64, scale: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    if x == 0.0 && shape == 1.0 {
        1.0 / scale
    } else {
        ((shape - 1.0) * x.ln() - x / scale - gammaln(shape) - shape * scale.ln()).exp()
    }
}
pub fn gamma_cdf(x: f64, shape: f64, scale: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    low_reg_gamma(shape, x / scale)
}
pub fn gamma_inv(p: f64, shape: f64, scale: f64) -> f64 {
    gammapinv(p, shape) * scale
}

pub fn lognormal_pdf(x: f64, mu: f64, sigma: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    (-x.ln() - 0.5 * (2.0 * PI).ln() - sigma.ln() - (x.ln() - mu).powi(2) / (2.0 * sigma * sigma)).exp()
}
pub fn lognormal_cdf(x: f64, mu: f64, sigma: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    0.5 + (0.5 * erf((x.ln() - mu) / (2.0 * sigma * sigma).sqrt()))
}
pub fn lognormal_inv(p: f64, mu: f64, sigma: f64) -> f64 {
    (-1.41421356237309505 * sigma * erfcinv(2.0 * p) + mu).exp()
}

pub fn normal_pdf(x: f64, mean: f64, std: f64) -> f64 {
    (-0.5 * (2.0 * PI).ln() - std.ln() - (x - mean).powi(2) / (2.0 * std * std)).exp()
}
pub fn normal_cdf(x: f64, mean: f64, std: f64) -> f64 {
    0.5 * (1.0 + erf((x - mean) / (2.0 * std * std).sqrt()))
}
pub fn normal_inv(p: f64, mean: f64, std: f64) -> f64 {
    -1.41421356237309505 * std * erfcinv(2.0 * p) + mean
}

pub fn studentt_cdf(x: f64, dof: f64) -> f64 {
    let dof2 = dof / 2.0;
    ibeta((x + (x * x + dof).sqrt()) / (2.0 * (x * x + dof).sqrt()), dof2, dof2)
}
pub fn studentt_inv(p: f64, dof: f64) -> f64 {
    let mut x = ibetainv(2.0 * p.min(1.0 - p), 0.5 * dof, 0.5);
    x = (dof * (1.0 - x) / x).sqrt();
    if p > 0.5 { x } else { -x }
}

pub fn binomial_pdf(k: f64, n: f64, p: f64) -> f64 {
    if p == 0.0 || p == 1.0 {
        if n * p == k { 1.0 } else { 0.0 }
    } else {
        combination(n, k) * p.powf(k) * (1.0 - p).powf(n - k)
    }
}

fn betinc(x: f64, a: f64, b: f64, eps: f64) -> f64 {
    let (mut a0, mut b0, mut a1, mut b1, mut m9, mut a2) = (0.0f64, 1.0f64, 1.0f64, 1.0f64, 0.0f64, 0.0f64);
    while ((a1 - a2) / a1).abs() > eps {
        a2 = a1;
        let mut c9 = -(a + m9) * (a + b + m9) * x / (a + 2.0 * m9) / (a + 2.0 * m9 + 1.0);
        a0 = a1 + c9 * a0;
        b0 = b1 + c9 * b0;
        m9 += 1.0;
        c9 = m9 * (b - m9) * x / (a + 2.0 * m9 - 1.0) / (a + 2.0 * m9);
        a1 = a0 + c9 * a1;
        b1 = b0 + c9 * b1;
        a0 /= b1;
        b0 /= b1;
        a1 /= b1;
        b1 = 1.0;
    }
    a1 / a
}

pub fn binomial_cdf(x: f64, n: f64, p: f64) -> f64 {
    let eps = 1e-10;
    if x < 0.0 {
        return 0.0;
    }
    if x >= n {
        return 1.0;
    }
    if !(0.0..=1.0).contains(&p) || n <= 0.0 {
        return f64::NAN;
    }
    let x = x.floor();
    let z = p;
    let a = x + 1.0;
    let b = n - x;
    let s = a + b;
    let bt = (gammaln(s) - gammaln(b) - gammaln(a) + a * z.ln() + b * (1.0 - z).ln()).exp();
    let betacdf = if z < (a + 1.0) / (s + 2.0) { bt * betinc(z, a, b, eps) } else { 1.0 - bt * betinc(1.0 - z, b, a, eps) };
    super::jsnum::math_round((1.0 - betacdf) * (1.0 / eps)) / (1.0 / eps)
}

/// `negbin.pdf` (`false` fuer nicht ganzzahlige k → 0)
pub fn negbin_pdf(k: f64, r: f64, p: f64) -> f64 {
    let k32 = if k.is_finite() { (k as i64 as u32) as f64 } else { 0.0 };
    if k != k32 {
        return 0.0;
    }
    if k < 0.0 {
        return 0.0;
    }
    combination(k + r - 1.0, r - 1.0) * (1.0 - p).powf(k) * p.powf(r)
}
pub fn negbin_cdf(x: f64, r: f64, p: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    let mut s = 0.0;
    let mut k = 0.0;
    while k <= x {
        s += negbin_pdf(k, r, p);
        k += 1.0;
    }
    s
}

pub fn poisson_pdf(k: f64, l: f64) -> f64 {
    if l < 0.0 || k % 1.0 != 0.0 || k < 0.0 {
        return 0.0;
    }
    l.powf(k) * (-l).exp() / factorial(k)
}
pub fn poisson_cdf(x: f64, l: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    let mut arr = Vec::new();
    let mut k = 0.0;
    while k <= x {
        arr.push(poisson_pdf(k, l));
        k += 1.0;
    }
    sum(&arr)
}

pub fn normalci(value: f64, alpha: f64, sd: f64, n: f64) -> [f64; 2] {
    let change = (normal_inv(alpha / 2.0, 0.0, 1.0) * sd / n.sqrt()).abs();
    [value - change, value + change]
}

pub fn tci(value: f64, alpha: f64, sd: f64, n: f64) -> [f64; 2] {
    let change = (studentt_inv(alpha / 2.0, n - 1.0) * sd / n.sqrt()).abs();
    [value - change, value + change]
}
