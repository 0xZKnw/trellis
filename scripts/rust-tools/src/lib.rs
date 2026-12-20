//! Validate complete Cargo suites and proof logs without running the engine.

#[derive(Debug, Default, PartialEq)]
pub struct Totals {
    pub suites: u64,
    pub passed: u64,
    pub ignored: u64,
}

fn summary(line: &str) -> Option<(&str, u64, u64, u64)> {
    let (status, rest) = line.strip_prefix("test result: ")?.split_once(". ")?;
    let (passed, rest) = rest.split_once(" passed; ")?;
    let (failed, rest) = rest.split_once(" failed; ")?;
    let (ignored, rest) = rest.split_once(" ignored; ")?;
    let (measured, rest) = rest.split_once(" measured; ")?;
    let (filtered, _) = rest.split_once(" filtered out;")?;
    measured.parse::<u64>().ok()?;
    // Filtered child reruns also print summaries in the parent's stdout.
    if filtered != "0" {
        return None;
    }
    Some((
        status,
        passed.parse().ok()?,
        failed.parse().ok()?,
        ignored.parse().ok()?,
    ))
}

pub fn check_counts(text: &str, suites: u64, minimum: u64) -> Result<Totals, Vec<String>> {
    let mut total = Totals::default();
    let mut errors = Vec::new();
    for (status, passed, failed, ignored) in text.lines().filter_map(summary) {
        total.suites += 1;
        let index = total.suites;
        if status != "ok" || failed != 0 {
            errors.push(format!("suite {index}: {status} with {failed} failed"));
        }
        if passed == 0 {
            errors.push(format!("suite {index} ran no test"));
        }
        total.passed = total
            .passed
            .checked_add(passed)
            .ok_or_else(|| vec!["passed count overflow".into()])?;
        total.ignored = total
            .ignored
            .checked_add(ignored)
            .ok_or_else(|| vec!["ignored count overflow".into()])?;
    }
    if total.suites != suites || suites == 0 {
        errors.insert(
            0,
            format!("expected {suites} test suites, found {}", total.suites),
        );
    }
    if total.passed < minimum {
        errors.push(format!(
            "{} tests passed, expected at least {minimum}",
            total.passed
        ));
    }
    if errors.is_empty() {
        Ok(total)
    } else {
        Err(errors)
    }
}

fn verdict(code: Option<i32>, mutant: bool, failures: u32, checks: u32, exact: bool) -> bool {
    checks > 0
        && match code {
            Some(0) => !mutant && failures == 0 && !exact,
            Some(1) => mutant && failures == 1 && exact,
            _ => false,
        }
}

#[cfg(kani)]
#[kani::proof]
fn mutation_requires_exact_failure_and_completed_checks() {
    let code = kani::any();
    let mutant = kani::any();
    let failures = kani::any();
    let checks = kani::any();
    let exact = kani::any();
    let valid = verdict(code, mutant, failures, checks, exact);
    assert_eq!(
        valid,
        checks != 0
            && code == Some(i32::from(mutant))
            && failures == u32::from(mutant)
            && exact == mutant
    );
    kani::cover!(valid && mutant);
    kani::cover!(valid && !mutant);
    kani::cover!(!valid && code == Some(124));
    kani::cover!(!valid && code.is_none());
}

pub fn proof_verified(code: Option<i32>, text: &str, harness: &str, fault: Option<&str>) -> bool {
    let mut harnesses = text
        .lines()
        .filter_map(|line| line.strip_prefix("Checking harness "));
    if harnesses.next().and_then(|s| s.strip_suffix("...")) != Some(harness)
        || harnesses.next().is_some()
    {
        return false;
    }
    let mut checks = None;
    let mut coverage = None;
    let mut failure = None;
    let mut status = None;
    for line in text.lines().map(str::trim) {
        if let Some(value) = line.strip_prefix("** ") {
            let mut fields = value.split_whitespace();
            let Some(n) = fields.next().and_then(|v| v.parse::<u32>().ok()) else {
                return false;
            };
            if fields.next() != Some("of") {
                return false;
            }
            let Some(total) = fields.next().and_then(|v| v.parse::<u32>().ok()) else {
                return false;
            };
            match fields.next() {
                Some("failed") if checks.is_none() => checks = Some((n, total)),
                Some("cover")
                    if coverage.is_none() && value.ends_with("cover properties satisfied") =>
                {
                    coverage = Some(n == total && n > 0)
                }
                _ => return false,
            }
        } else if let Some(value) = line.strip_prefix("Failed Checks: ") {
            if failure.is_some() {
                return false;
            }
            let Some(assertion) = value.strip_prefix("assertion failed: ") else {
                return false;
            };
            failure = Some(assertion);
        } else if let Some(value) = line.strip_prefix("VERIFICATION:- ")
            && status.replace(value).is_some()
        {
            return false;
        }
    }
    let Some((failed, total)) = checks else {
        return false;
    };
    let (expected, summary) = if fault.is_some() {
        (
            "FAILED",
            "Complete - 0 successfully verified harnesses, 1 failures, 1 total.",
        )
    } else {
        (
            "SUCCESSFUL",
            "Complete - 1 successfully verified harnesses, 0 failures, 1 total.",
        )
    };
    verdict(code, fault.is_some(), failed, total, failure.is_some())
        && failure == fault
        && status == Some(expected)
        && (fault.is_some() || coverage == Some(true))
        && text.trim_end().lines().last() == Some(summary)
}
