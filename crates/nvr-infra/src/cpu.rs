//! Cálculo de uso de CPU del proceso (lo usa el probe `h265_probe`).

/// % de CPU = tiempo de CPU / (tiempo real × núcleos) × 100.
pub fn cpu_percent(cpu_secs: f64, wall_secs: f64, cores: u32) -> f64 {
    let capacity = wall_secs * f64::from(cores);
    if capacity <= 0.0 {
        return 0.0;
    }
    cpu_secs / capacity * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saturated_machine_is_100_percent() {
        assert_eq!(cpu_percent(8.0, 2.0, 4), 100.0);
    }

    #[test]
    fn an_idle_process_is_0_percent() {
        assert_eq!(cpu_percent(0.0, 5.0, 4), 0.0);
    }

    #[test]
    fn one_busy_core_out_of_four_is_25_percent() {
        assert_eq!(cpu_percent(2.0, 2.0, 4), 25.0);
    }

    #[test]
    fn a_zero_interval_or_zero_cores_gives_0_instead_of_nan() {
        assert_eq!(cpu_percent(1.0, 0.0, 4), 0.0);
        assert_eq!(cpu_percent(1.0, 2.0, 0), 0.0);
    }
}
