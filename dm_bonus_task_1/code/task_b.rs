use num_rational::BigRational as Q;
use num_traits::{One, ToPrimitive, Zero};
use std::collections::BTreeSet;
use std::env;
use std::process::ExitCode;

type Point = (Q, Q);
type Curve = Vec<Point>;

struct Rule {
    term: &'static str,
    input: Curve,
    output: Curve,
}

fn q(n: i64, d: i64) -> Q {
    Q::new(n.into(), d.into())
}

fn curve(points: &[(i64, i64)], x_scale: i64, y_scale: i64) -> Curve {
    points
        .iter()
        .map(|&(x, y)| (q(x, x_scale), q(y, y_scale)))
        .collect()
}

fn rules() -> [Rule; 3] {
    [
        Rule {
            term: "чисто",
            input: curve(&[(0, 1), (25, 1), (60, 0), (100, 0)], 100, 1),
            output: curve(&[(0, 1), (20, 1), (45, 0), (100, 0)], 1, 1),
        },
        Rule {
            term: "дым",
            input: curve(
                &[(0, 4), (1, 4), (3, 8), (5, 2), (7, 9), (9, 7), (10, 7)],
                10,
                10,
            ),
            output: curve(&[(0, 0), (25, 0), (50, 1), (75, 0), (100, 0)], 1, 1),
        },
        Rule {
            term: "гарь",
            input: curve(&[(0, 0), (5, 0), (8, 1), (10, 1)], 10, 1),
            output: curve(&[(0, 0), (60, 0), (85, 1), (100, 1)], 1, 1),
        },
    ]
}

fn value(points: &[Point], x: &Q) -> Q {
    for segment in points.windows(2) {
        let [(a, fa), (b, fb)] = segment else {
            unreachable!()
        };
        if a <= x && x <= b {
            return fa + (fb - fa) * (x - a) / (b - a);
        }
    }
    unreachable!("точка должна лежать в области определения");
}

fn clipped(points: &[Point], height: &Q) -> Curve {
    let mut result = Vec::new();
    for segment in points.windows(2) {
        let [(a, fa), (b, fb)] = segment else {
            unreachable!()
        };
        result.push((a.clone(), fa.min(height).clone()));
        if fa.min(fb) < height && height < fa.max(fb) {
            let x = a + (b - a) * (height - fa) / (fb - fa);
            result.push((x, height.clone()));
        }
    }
    let (x, y) = points.last().expect("каждый терм задан вершинами");
    result.push((x.clone(), y.min(height).clone()));
    result
}

fn upper_envelope(curves: &[Curve]) -> Curve {
    let knots: BTreeSet<_> = curves.iter().flatten().map(|(x, _)| x.clone()).collect();
    let knots: Vec<_> = knots.into_iter().collect();
    let mut crossings = BTreeSet::new();
    for bounds in knots.windows(2) {
        let (a, b) = (&bounds[0], &bounds[1]);
        let ends: Vec<_> = curves
            .iter()
            .map(|curve| (value(curve, a), value(curve, b)))
            .collect();
        for (j, (ja, jb)) in ends.iter().enumerate() {
            for (ka, kb) in &ends[..j] {
                let diff_a = ja - ka;
                let diff_b = jb - kb;
                if &diff_a * &diff_b < Q::zero() {
                    let x = a + (b - a) * &diff_a / (&diff_a - &diff_b);
                    crossings.insert(x);
                }
            }
        }
    }
    crossings.extend(knots);
    let mut envelope: Curve = Vec::new();
    for x in crossings {
        let y = curves
            .iter()
            .map(|curve| value(curve, &x))
            .max()
            .expect("есть выходные термы");
        if let [.., (a, fa), (b, fb)] = envelope.as_slice() {
            if (fb - fa) * (&x - b) == (&y - fb) * (b - a) {
                envelope.pop();
            }
        }
        envelope.push((x, y));
    }
    envelope
}

struct Defuzzified {
    centroid: Q,
    maximum: Q,
    area: Q,
    moment: Q,
}

fn defuzzify(points: &[Point]) -> Result<Defuzzified, String> {
    let mut area = Q::zero();
    let mut moment = Q::zero();
    let height = points
        .iter()
        .map(|(_, y)| y)
        .max()
        .expect("есть вершины огибающей");
    let mut maxima = points
        .iter()
        .filter_map(|(x, y)| (y == height).then_some(x));
    let first = maxima.next().expect("пик огибающей");
    let last = maxima.next_back().unwrap_or(first);
    let two = q(2, 1);
    let six = q(6, 1);
    for segment in points.windows(2) {
        let [(a, fa), (b, fb)] = segment else {
            unreachable!()
        };
        area += (b - a) * (fa + fb) / &two;
        moment += (b - a) * ((&two * a + b) * fa + (a + &two * b) * fb) / &six;
    }
    if area.is_zero() {
        return Err("не сработало ни одно правило".into());
    }
    Ok(Defuzzified {
        centroid: &moment / &area,
        maximum: (first + last) / two,
        area,
        moment,
    })
}

fn parse_input(text: &str) -> Result<Q, String> {
    let rational = if let Some((whole, fraction)) = text.split_once('.') {
        if !(whole.bytes().any(|b| b.is_ascii_digit())
            || fraction.bytes().any(|b| b.is_ascii_digit()))
        {
            return Err(format!("неверное число: {text}"));
        }
        format!(
            "{}{fraction}/1{}",
            if whole.is_empty() { "0" } else { whole },
            "0".repeat(fraction.len())
        )
    } else {
        text.to_owned()
    };
    let x: Q = rational
        .parse()
        .map_err(|_| format!("неверное число: {text}"))?;
    if x < Q::zero() || x > Q::one() {
        return Err(format!("задымлённость {x} вне диапазона от 0 до 1"));
    }
    Ok(x)
}

fn decimal(value: &Q) -> f64 {
    value.to_f64().expect("значение для печати представимо")
}

fn verify_cuts(rules: &[Rule]) {
    println!("Проверка срезов на пяти калибровочных точках:");
    for rule in rules {
        let measured: Vec<_> = [1, 3, 5, 7, 9]
            .into_iter()
            .map(|x| value(&rule.input, &q(x, 10)))
            .collect();
        let levels: BTreeSet<_> = measured.iter().collect();
        let cuts: Vec<_> = levels
            .into_iter()
            .map(|level| {
                let members: Vec<_> = measured.iter().map(|degree| degree >= level).collect();
                (level, members)
            })
            .collect();
        let recovered: Vec<_> = (0..measured.len())
            .map(|index| {
                cuts.iter()
                    .rev()
                    .find(|(_, members)| members[index])
                    .expect("хотя бы один срез")
                    .0
            })
            .collect();
        assert!(recovered.iter().copied().eq(measured.iter()));
        println!(
            "{}: {}",
            rule.term,
            recovered
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}

fn run() -> Result<(), String> {
    let mut inputs = env::args()
        .skip(1)
        .map(|arg| parse_input(&arg))
        .collect::<Result<Vec<_>, _>>()?;
    if inputs.is_empty() {
        inputs = vec![q(1, 10), q(9, 10), q(77, 100)];
    }
    let rules = rules();
    for x in inputs {
        let degrees: Vec<_> = rules.iter().map(|rule| value(&rule.input, &x)).collect();
        let clipped_curves: Vec<_> = rules
            .iter()
            .zip(&degrees)
            .map(|(rule, height)| clipped(&rule.output, height))
            .collect();
        let envelope = upper_envelope(&clipped_curves);
        let result = defuzzify(&envelope)?;
        let levels = rules
            .iter()
            .zip(&degrees)
            .map(|(rule, degree)| format!("{} = {degree}", rule.term))
            .collect::<Vec<_>>();
        println!("x = {}; степени: {}", decimal(&x), levels.join(", "));
        let points = envelope
            .iter()
            .map(|(a, b)| format!("({a}; {b})"))
            .collect::<Vec<_>>();
        println!("огибающая: {}", points.join(" "));
        println!(
            "площадь={:.6}, момент={:.6}",
            decimal(&result.area),
            decimal(&result.moment)
        );
        println!(
            "центр тяжести={:.4}%, максимум={:.4}%",
            decimal(&result.centroid),
            decimal(&result.maximum)
        );
    }
    verify_cuts(&rules);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
