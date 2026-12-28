//! Where the user is: the time zone, the locale, the first day of the
//! week, and the hour cycle, read from the browser's `Intl`.

use js_sys::Reflect;
use viewwire_protocol::v1::Capabilities;
use viewwire_protocol::v1::capabilities::HourCycle;
use wasm_bindgen::{JsCast, JsValue};

/// What `Intl` says, in the capabilities' fields; what it does not say,
/// or what would break a limit of the protocol, is left unknown.
pub fn region() -> Capabilities {
    let intl = Reflect::get(&js_sys::global(), &"Intl".into()).unwrap_or(JsValue::UNDEFINED);
    // The options a formatter of the time of day resolves to, with the
    // user's locale, time zone, and hour cycle.
    let options = construct(
        &intl,
        "DateTimeFormat",
        &[JsValue::UNDEFINED, hour_options()],
    )
    .and_then(|format| call(&format, "resolvedOptions", &[]));
    let text = |name: &str| {
        options
            .as_ref()
            .and_then(|options| Reflect::get(options, &name.into()).ok())
            .and_then(|value| value.as_string())
            .unwrap_or_default()
    };
    let locale = text("locale");
    let first_day = construct(&intl, "Locale", &[locale.clone().into()])
        .and_then(|tag| week_info(&tag))
        .and_then(|info| Reflect::get(&info, &"firstDay".into()).ok())
        .and_then(|day| day.as_f64())
        .unwrap_or(0.0);
    known(Capabilities {
        time_zone: text("timeZone"),
        locale,
        first_day_of_week: first_day as u32,
        hour_cycle: hour_cycle(&text("hourCycle")).into(),
        ..Capabilities::default()
    })
}

/// `{ hour: "numeric" }`, so that the formatter resolves an hour cycle.
fn hour_options() -> JsValue {
    let options = js_sys::Object::new();
    let _ = Reflect::set(&options, &"hour".into(), &"numeric".into());
    options.into()
}

/// `new Intl[name](...args)`, if there is such a constructor and it does
/// not throw.
fn construct(intl: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
    let constructor = Reflect::get(intl, &name.into())
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    Reflect::construct(&constructor, &args.iter().collect()).ok()
}

/// `target[name](...args)`, if it is a method and does not throw.
fn call(target: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
    let method = Reflect::get(target, &name.into())
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    Reflect::apply(&method, target, &args.iter().collect()).ok()
}

/// A locale's week, from `getWeekInfo()` or, in browsers that shipped it
/// first, the property `weekInfo`.
fn week_info(locale: &JsValue) -> Option<JsValue> {
    call(locale, "getWeekInfo", &[])
        .or_else(|| Reflect::get(locale, &"weekInfo".into()).ok())
        .filter(JsValue::is_object)
}

/// The hour cycle that `Intl` names `h11`, `h12`, `h23`, or `h24`.
fn hour_cycle(name: &str) -> HourCycle {
    match name {
        "h11" | "h12" => HourCycle::HourCycle12,
        "h23" | "h24" => HourCycle::HourCycle24,
        _ => HourCycle::Unspecified,
    }
}

/// `region` with each field that breaks a limit of the protocol left
/// unknown, so that a browser's odd answer costs only that field.
fn known(mut region: Capabilities) -> Capabilities {
    use viewwire_protocol::capabilities::invalid;
    let base = || Capabilities {
        screen_pixels_per_logical_pixel: 1.0,
        ..Capabilities::default()
    };
    let check = |change: &dyn Fn(&mut Capabilities)| {
        let mut one = base();
        change(&mut one);
        invalid(&one).is_none()
    };
    if !check(&|one| one.time_zone = region.time_zone.clone()) {
        region.time_zone.clear();
    }
    if !check(&|one| one.locale = region.locale.clone()) {
        region.locale.clear();
    }
    if !check(&|one| one.first_day_of_week = region.first_day_of_week) {
        region.first_day_of_week = 0;
    }
    region
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hour_cycles_are_twelve_or_twenty_four() {
        assert_eq!(hour_cycle("h12"), HourCycle::HourCycle12);
        assert_eq!(hour_cycle("h11"), HourCycle::HourCycle12);
        assert_eq!(hour_cycle("h23"), HourCycle::HourCycle24);
        assert_eq!(hour_cycle("h24"), HourCycle::HourCycle24);
        assert_eq!(hour_cycle(""), HourCycle::Unspecified);
    }

    #[test]
    fn what_breaks_a_limit_is_unknown() {
        let region = known(Capabilities {
            time_zone: "Not a zone!".into(),
            locale: "zh-TW".into(),
            first_day_of_week: 9,
            ..Capabilities::default()
        });
        assert_eq!(region.time_zone, "");
        assert_eq!(region.locale, "zh-TW");
        assert_eq!(region.first_day_of_week, 0);
        let fine = known(Capabilities {
            time_zone: "Asia/Taipei".into(),
            first_day_of_week: 7,
            ..Capabilities::default()
        });
        assert_eq!(fine.time_zone, "Asia/Taipei");
        assert_eq!(fine.first_day_of_week, 7);
    }
}
