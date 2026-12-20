//! `datetime.fromisoformat` do CPython 3.14, portado de `Modules/_datetimemodule.c`.

const MICROS_PER_SECOND: i64 = 1_000_000;
const SECONDS_PER_DAY: i64 = 86_400;

/// Resultado de `fromisoformat`: instante local e deslocamento, quando existir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedDateTime {
    local_micros: i64,
    pub offset_micros: Option<i64>,
}

impl ParsedDateTime {
    /// Microssegundos desde a época Unix, em UTC. `None` para valores sem timezone.
    pub fn utc_micros(self) -> Option<i64> {
        self.offset_micros.map(|offset| self.local_micros - offset)
    }
}

/// Bytes da entrada, com o NUL terminador que o algoritmo original lê ao final.
struct Input<'a>(&'a [u8]);

impl Input<'_> {
    fn at(&self, index: usize) -> u8 {
        self.0.get(index).copied().unwrap_or(0)
    }

    fn digits(&self, start: usize, count: usize) -> Option<(i64, usize)> {
        let mut value = 0;
        for offset in 0..count {
            let byte = self.at(start + offset);
            if !byte.is_ascii_digit() {
                return None;
            }
            value = value * 10 + i64::from(byte - b'0');
        }
        Some((value, start + count))
    }
}

/// `datetime.fromisoformat(value)`; `None` equivale a `ValueError`.
pub fn from_iso_format(value: &str) -> Option<ParsedDateTime> {
    let bytes = value.as_bytes();
    let input = Input(bytes);
    if bytes.len() < 7 {
        return None;
    }
    let separator = find_separator(&input)?;
    let (year, month, day) = parse_date(&input, separator)?;

    let mut time = ParsedTime::default();
    let mut offset = None;
    if bytes.len() > separator {
        let lead = input.at(separator);
        let advance = if lead & 0x80 == 0 {
            1
        } else {
            match lead & 0xf0 {
                0xe0 => 3,
                0xf0 => 4,
                _ => 2,
            }
        };
        (time, offset) = parse_time(&input, separator + advance)?;
    }

    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    if day < 1 || day > days_in_month(year, month) {
        return None;
    }
    let mut hour = time.hour;
    let mut extra_days = 0;
    if hour == 24 {
        if time.minute != 0 || time.second != 0 || time.micros != 0 {
            return None;
        }
        hour = 0;
        extra_days = 1;
        if year == 9999 && month == 12 && day == 31 {
            return None;
        }
    }
    if hour > 23 || time.minute > 59 || time.second > 59 {
        return None;
    }
    if let Some(offset) = offset
        && offset.abs() >= SECONDS_PER_DAY * MICROS_PER_SECOND
    {
        return None;
    }
    let days = days_from_civil(year, month, day) + extra_days;
    let seconds = days * SECONDS_PER_DAY + hour * 3600 + time.minute * 60 + time.second;
    Some(ParsedDateTime {
        local_micros: seconds * MICROS_PER_SECOND + time.micros,
        offset_micros: offset,
    })
}

/// `date.fromisoformat(value)` seguido de `parsed.isoformat() == value`.
pub fn is_canonical_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let input = Input(bytes);
    let (Some((year, _)), Some((month, _)), Some((day, _))) =
        (input.digits(0, 4), input.digits(5, 2), input.digits(8, 2))
    else {
        return false;
    };
    (1..=9999).contains(&year)
        && (1..=12).contains(&month)
        && day >= 1
        && day <= days_in_month(year, month)
}

fn find_separator(input: &Input<'_>) -> Option<usize> {
    let len = input.0.len();
    if len == 7 {
        return Some(7);
    }
    if input.at(4) == b'-' {
        if input.at(5) == b'W' {
            if len < 8 {
                return None;
            }
            if len > 8 && input.at(8) == b'-' {
                if len == 9 {
                    return None;
                }
                if len > 10 && input.at(10).is_ascii_digit() {
                    return Some(8);
                }
                return Some(10);
            }
            return Some(8);
        }
        return Some(10);
    }
    if input.at(4) == b'W' {
        let mut index = 7;
        while index < len && input.at(index).is_ascii_digit() {
            index += 1;
        }
        if index < 9 {
            return Some(index);
        }
        return Some(if index % 2 == 0 { 7 } else { 8 });
    }
    Some(8)
}

fn parse_date(input: &Input<'_>, len: usize) -> Option<(i64, i64, i64)> {
    let (year, mut p) = input.digits(0, 4)?;
    let uses_separator = input.at(p) == b'-';
    if uses_separator {
        p += 1;
    }
    if input.at(p) == b'W' {
        let (week, mut p) = input.digits(p + 1, 2)?;
        let weekday = if p < len {
            if uses_separator {
                if input.at(p) != b'-' {
                    return None;
                }
                p += 1;
            }
            input.digits(p, 1)?.0
        } else {
            1
        };
        return iso_week_to_ymd(year, week, weekday);
    }
    let (month, mut p) = input.digits(p, 2)?;
    if uses_separator {
        if input.at(p) != b'-' {
            return None;
        }
        p += 1;
    }
    let (day, _) = input.digits(p, 2)?;
    Some((year, month, day))
}

#[derive(Default, Clone, Copy)]
struct ParsedTime {
    hour: i64,
    minute: i64,
    second: i64,
    micros: i64,
}

/// `parse_hh_mm_ss_ff`. O booleano indica se sobrou conteúdo depois do horário.
fn parse_hh_mm_ss_ff(input: &Input<'_>, start: usize, end: usize) -> Option<(ParsedTime, bool)> {
    let mut time = ParsedTime::default();
    let mut p = start;
    let mut has_separator = true;
    for component in 0..3 {
        let (value, next) = input.digits(p, 2)?;
        match component {
            0 => time.hour = value,
            1 => time.minute = value,
            _ => time.second = value,
        }
        p = next;
        let c = input.at(p);
        p += 1;
        if component == 0 {
            has_separator = c == b':';
        }
        if p >= end {
            if c == b'.' || c == b',' {
                return None; // Marca decimal sem dígitos.
            }
            return Some((time, c != 0));
        } else if has_separator && c == b':' {
            if component == 2 {
                return None;
            }
        } else if c == b'.' || c == b',' {
            if component < 2 {
                return None;
            }
            break;
        } else if !has_separator {
            p -= 1;
        } else {
            return None;
        }
    }
    let remaining = end.checked_sub(p)?;
    let to_parse = remaining.min(6);
    let (micros, mut p) = input.digits(p, to_parse)?;
    const CORRECTION: [i64; 6] = [1_000_000, 100_000, 10_000, 1_000, 100, 10];
    time.micros = if to_parse < 6 {
        micros * CORRECTION[to_parse]
    } else {
        micros
    };
    while input.at(p).is_ascii_digit() {
        p += 1;
    }
    Some((time, input.at(p) != 0))
}

fn parse_time(input: &Input<'_>, start: usize) -> Option<(ParsedTime, Option<i64>)> {
    let end = input.0.len();
    let mut tz_pos = start;
    loop {
        if matches!(input.at(tz_pos), b'Z' | b'+' | b'-') {
            break;
        }
        tz_pos += 1;
        if tz_pos >= end {
            break;
        }
    }
    let (time, trailing) = parse_hh_mm_ss_ff(input, start, tz_pos)?;
    if tz_pos >= end {
        if trailing {
            return None;
        }
        return Some((time, None));
    }
    if input.at(tz_pos) == b'Z' {
        if input.at(tz_pos + 1) != 0 {
            return None;
        }
        return Some((time, Some(0)));
    }
    let sign = if input.at(tz_pos) == b'-' { -1 } else { 1 };
    let (tz, trailing) = parse_hh_mm_ss_ff(input, tz_pos + 1, end)?;
    if trailing {
        return None;
    }
    let seconds = tz.hour * 3600 + tz.minute * 60 + tz.second;
    Some((time, Some(sign * (seconds * MICROS_PER_SECOND + tz.micros))))
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Dias desde 1970-01-01 no calendário gregoriano proléptico.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y.rem_euclid(400);
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Data civil (ano, mês, dia) de um número de dias desde 1970-01-01, pelo algoritmo `civil_from_days`
/// de Howard Hinnant.
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn iso_week_to_ymd(year: i64, week: i64, weekday: i64) -> Option<(i64, i64, i64)> {
    if !(1..=9999).contains(&year) || week <= 0 || week > 53 {
        return None;
    }
    if !(1..=7).contains(&weekday) {
        return None;
    }
    // A semana 1 é a que contém a primeira quinta-feira do ano.
    let january_first = days_from_civil(year, 1, 1);
    let first_weekday = (january_first + 3).rem_euclid(7); // 0 = segunda-feira
    let week_one_monday = if first_weekday > 3 {
        january_first + 7 - first_weekday
    } else {
        january_first - first_weekday
    };
    if week == 53 {
        let has_week_53 = first_weekday == 3 || (first_weekday == 2 && is_leap(year));
        if !has_week_53 {
            return None;
        }
    }
    let (y, m, d) = civil_from_days(week_one_monday + (week - 1) * 7 + (weekday - 1));
    Some((y, m, d))
}

/// `AAAA-MM-DDTHH:MM:SSZ` de um instante UTC em microssegundos, com precisão de segundo.
pub fn format_utc_iso(utc_micros: i64) -> String {
    let seconds = utc_micros.div_euclid(1_000_000);
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let second_of_day = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        second_of_day / 3_600,
        second_of_day % 3_600 / 60,
        second_of_day % 60
    )
}

/// Instante atual em microssegundos desde a época Unix.
pub fn now_utc_micros() -> i64 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("o relógio do sistema é posterior a 1970");
    i64::try_from(elapsed.as_micros()).expect("o instante atual cabe em i64")
}
