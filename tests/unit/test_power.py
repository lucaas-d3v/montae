from __future__ import annotations

import pytest

from app.compatibility.power import evaluate_psu_adequacy
from app.domain.enums import ComponentType, PowerValueBasis, PsuAdequacy
from tests.helpers import make_component


def test_published_cpu_and_gpu_plus_allowances_are_adequate_by_model() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "500"})
    components = (
        make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "105"}),
        make_component("mb1", ComponentType.MOTHERBOARD),
        make_component("ram1", ComponentType.RAM),
        make_component("st1", ComponentType.STORAGE),
        make_component("gpu1", ComponentType.GPU, specs={"power_draw_watts": "150"}),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.ADEQUATE_BY_MODEL
    assert assessment.code == "psu_wattage_sufficient"
    assert assessment.published_watts == 255
    assert assessment.allowance_watts == 40
    assert assessment.subtotal_watts == 295
    assert assessment.safety_margin_watts == 89
    assert assessment.required_watts == 384
    assert assessment.power_data_complete is True
    assert assessment.missing_component_ids == ()
    assert {estimate.basis for estimate in assessment.estimates} == {
        PowerValueBasis.PUBLISHED,
        PowerValueBasis.MODEL_ESTIMATE,
    }
    allowances = {
        estimate.component_id: estimate.watts
        for estimate in assessment.estimates
        if estimate.basis is PowerValueBasis.MODEL_ESTIMATE
    }
    assert allowances == {"mb1": 30, "ram1": 5, "st1": 5}


def test_missing_cpu_power_keeps_psu_unknown_even_with_a_large_psu() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "650"})
    components = (
        make_component("cpu1", ComponentType.CPU),
        make_component("mb1", ComponentType.MOTHERBOARD),
        make_component("ram1", ComponentType.RAM),
        make_component("st1", ComponentType.STORAGE),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.UNKNOWN
    assert assessment.code == "missing_power_data"
    assert assessment.power_data_complete is False
    assert assessment.missing_component_ids == ("cpu1",)
    assert "cpu1" in assessment.reason


def test_known_lower_bound_can_reject_an_incomplete_assessment() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "40"})
    components = (
        make_component("cpu1", ComponentType.CPU),
        make_component("mb1", ComponentType.MOTHERBOARD),
        make_component("ram1", ComponentType.RAM),
        make_component("st1", ComponentType.STORAGE),
        make_component("gpu1", ComponentType.GPU),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.INSUFFICIENT
    assert assessment.code == "psu_wattage_insufficient"
    assert assessment.missing_component_ids == ("cpu1", "gpu1")
    assert "lower-bound" in assessment.reason


def test_missing_motherboard_ram_and_storage_power_uses_documented_allowances() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "500"})
    components = (
        make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "85"}),
        make_component("mb1", ComponentType.MOTHERBOARD),
        make_component("ram1", ComponentType.RAM),
        make_component("st1", ComponentType.STORAGE),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.ADEQUATE_BY_MODEL
    assert assessment.power_data_complete is True
    assert assessment.missing_component_ids == ()
    assert assessment.subtotal_watts == 125
    assert assessment.safety_margin_percent == 30
    assert assessment.required_watts == 163


def test_explicit_component_power_overrides_the_category_allowance() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "500"})
    components = (
        make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "100"}),
        make_component("mb1", ComponentType.MOTHERBOARD, specs={"power_draw_watts": "12"}),
        make_component("ram1", ComponentType.RAM, specs={"consumption_watts": "3"}),
        make_component("st1", ComponentType.STORAGE, specs={"power_draw_watts": "4"}),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.published_watts == 119
    assert assessment.allowance_watts == 0
    assert assessment.subtotal_watts == 119
    assert all(estimate.basis is PowerValueBasis.PUBLISHED for estimate in assessment.estimates)
    assert assessment.adequacy is PsuAdequacy.ADEQUATE_BY_MODEL


def test_published_values_without_allowances_are_not_confirmed() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "500"})
    components = (
        make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "100"}),
        make_component("mb1", ComponentType.MOTHERBOARD, specs={"power_draw_watts": "0"}),
        make_component("ram1", ComponentType.RAM, specs={"power_draw_watts": "0"}),
        make_component("st1", ComponentType.STORAGE, specs={"power_draw_watts": "0"}),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.allowance_watts == 0
    assert assessment.power_data_complete is True
    assert assessment.adequacy is PsuAdequacy.ADEQUATE_BY_MODEL
    assert assessment.adequacy is not PsuAdequacy.CONFIRMED


@pytest.mark.parametrize(
    ("psu_watts", "expected"),
    [(130, PsuAdequacy.ADEQUATE_BY_MODEL), (129, PsuAdequacy.INSUFFICIENT)],
)
def test_safety_margin_boundary_is_exact(psu_watts: int, expected: PsuAdequacy) -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": str(psu_watts)})
    components = (
        make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "100"}),
        make_component("mb1", ComponentType.MOTHERBOARD, specs={"power_draw_watts": "0"}),
        make_component("ram1", ComponentType.RAM, specs={"power_draw_watts": "0"}),
        make_component("st1", ComponentType.STORAGE, specs={"power_draw_watts": "0"}),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.subtotal_watts == 100
    assert assessment.required_watts == 130
    assert assessment.adequacy is expected


def test_missing_psu_wattage_is_unknown() -> None:
    psu = make_component("psu1", ComponentType.PSU)
    components = (make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "85"}),)

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.UNKNOWN
    assert assessment.code == "missing_psu_wattage"
    assert assessment.psu_watts is None


def test_invalid_psu_wattage_is_unknown() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "lots"})
    components = (make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "85"}),)

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.UNKNOWN
    assert assessment.code == "invalid_psu_wattage"


def test_missing_or_wrong_psu_type_is_unknown() -> None:
    components = (make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "85"}),)
    cpu_component = make_component("cpu2", ComponentType.CPU, specs={"wattage": "500"})

    assert evaluate_psu_adequacy(None, components).code == "missing_psu"
    assert evaluate_psu_adequacy(cpu_component, components).code == "unexpected_component_type"


@pytest.mark.parametrize("margin", [-1, 1001])
def test_invalid_safety_margin_is_rejected(margin: int) -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "500"})

    with pytest.raises(ValueError):
        evaluate_psu_adequacy(psu, (), safety_margin_percent=margin)


def test_sufficient_estimate_results_in_adequate_by_model() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "600"})
    components = (
        make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "95"}),
        make_component("mb1", ComponentType.MOTHERBOARD),
        make_component("ram1", ComponentType.RAM),
        make_component("st1", ComponentType.STORAGE),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.ADEQUATE_BY_MODEL
    assert assessment.power_data_complete is True


def test_missing_essential_data_remains_unknown() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "650"})
    components = (
        make_component("cpu1", ComponentType.CPU),
        make_component("mb1", ComponentType.MOTHERBOARD),
    )

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.UNKNOWN
    assert assessment.power_data_complete is False


def test_insufficient_psu_does_not_allow_recommendation_path() -> None:
    psu = make_component("psu1", ComponentType.PSU, specs={"wattage": "40"})
    components = (make_component("cpu1", ComponentType.CPU, specs={"tdp_watts": "200"}),)

    assessment = evaluate_psu_adequacy(psu, components)

    assert assessment.adequacy is PsuAdequacy.INSUFFICIENT
