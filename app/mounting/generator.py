from __future__ import annotations

from app.catalog.catalog import Catalog
from app.compatibility.power import evaluate_psu_adequacy
from app.compatibility.rules import (
    check_case,
    check_cooler,
    check_cpu_motherboard,
    check_gpu,
    check_ram,
    cpu_has_integrated_graphics,
)
from app.domain.compat import RuleCheck
from app.domain.component import Component
from app.domain.enums import (
    CompatStatus,
    ComponentType,
    Currency,
    FinancialStatus,
    PsuAdequacy,
    RecommendationStatus,
)
from app.domain.mount import MountRequest
from app.domain.price import Money
from app.mounting.build import BuildConfig, GenerationResult, Rejection
from app.mounting.errors import UnsupportedMountOptionError
from app.mounting.ranking import rank_configs

DEFAULT_MAX_COMBOS = 50_000
_REQUIRED_ORDER = (
    ComponentType.CPU,
    ComponentType.MOTHERBOARD,
    ComponentType.RAM,
    ComponentType.STORAGE,
    ComponentType.PSU,
    ComponentType.COOLER,
    ComponentType.CASE,
)


def _group_candidates(catalog: Catalog) -> dict[ComponentType, list[Component]]:
    groups: dict[ComponentType, list[Component]] = {
        component_type: [] for component_type in ComponentType
    }
    for component in catalog.components:
        groups[component.component_type].append(component)
    return groups


def _calculate_costs(
    catalog: Catalog,
    components: list[Component],
    currency: Currency,
) -> tuple[Money | None, Money, tuple[str, ...], tuple[str, ...], tuple[str, ...]]:
    """Return total, known subtotal, missing, stale and incomparable price ids.

    The known subtotal includes only components with a price in the requested
    currency. Missing prices are never treated as zero when building the total.
    Prices in other currencies do not count, are not converted, and are exposed
    separately in ``incomparable``.
    """

    subtotal_cents = 0
    missing: list[str] = []
    stale: list[str] = []
    incomparable: list[str] = []
    seen: set[str] = set()

    for component in components:
        if component.id in seen:
            continue
        seen.add(component.id)
        price = catalog.price_for(component.id, currency)
        if price is None:
            missing.append(component.id)
            if catalog.has_price_in_other_currency(component.id, currency):
                incomparable.append(component.id)
            continue
        subtotal_cents += price.price_cents
        if catalog.is_price_stale(price):
            stale.append(component.id)

    known_subtotal = Money(subtotal_cents, currency)
    total = None if missing else known_subtotal
    return total, known_subtotal, tuple(missing), tuple(stale), tuple(incomparable)


def _power_components(
    *,
    cpu: Component,
    motherboard: Component,
    ram: Component,
    storage: Component,
    gpu: Component | None,
    cooler: Component | None,
    case: Component | None,
) -> tuple[Component, ...]:
    components: list[Component] = [cpu, motherboard, ram, storage]
    for optional in (gpu, cooler, case):
        if optional is not None:
            components.append(optional)
    return tuple(components)


def _financial_status(total: Money | None, budget_cents: int) -> FinancialStatus:
    if total is None:
        return FinancialStatus.INDETERMINATE
    if total.amount_cents > budget_cents:
        return FinancialStatus.OVER_BUDGET
    return FinancialStatus.WITHIN_BUDGET


def _recommendation_status(
    *,
    compatibility: CompatStatus,
    psu_adequacy_sufficient: bool,
    total: Money | None,
    financial_status: FinancialStatus,
    missing_prices: tuple[str, ...],
    stale_prices: tuple[str, ...],
    incomparable_prices: tuple[str, ...],
    spec_conflict_ids: tuple[str, ...],
) -> RecommendationStatus:
    if (
        compatibility == CompatStatus.CONFIRMED
        and psu_adequacy_sufficient
        and total is not None
        and financial_status == FinancialStatus.WITHIN_BUDGET
        and not missing_prices
        and not stale_prices
        and not incomparable_prices
        and not spec_conflict_ids
    ):
        return RecommendationStatus.RECOMMENDED
    return RecommendationStatus.REVIEW


def generate(
    catalog: Catalog,
    request: MountRequest,
    max_combos: int = DEFAULT_MAX_COMBOS,
) -> GenerationResult:
    if request.must_use_existing:
        raise UnsupportedMountOptionError("must_use_existing is not supported yet")
    if isinstance(max_combos, bool) or not isinstance(max_combos, int):
        raise TypeError("max_combos must be an integer")
    if max_combos < 0:
        raise ValueError("max_combos must not be negative")

    groups = _group_candidates(catalog)

    for required_type in _REQUIRED_ORDER:
        if not groups[required_type]:
            rejection = Rejection("missing_required", required_type.value)
            return GenerationResult(configs=(), rejected=(rejection,), limit_reached=False)

    cpus = groups[ComponentType.CPU]
    motherboards = groups[ComponentType.MOTHERBOARD]
    rams = groups[ComponentType.RAM]
    storages = groups[ComponentType.STORAGE]
    psus = groups[ComponentType.PSU]
    gpus = groups[ComponentType.GPU]
    coolers = groups[ComponentType.COOLER]
    cases = groups[ComponentType.CASE]

    configs: list[BuildConfig] = []
    rejected: list[Rejection] = []
    combos = 0
    limit_reached = False
    stop = False

    for cpu in cpus:
        if stop:
            break
        igpu_has, _ = cpu_has_integrated_graphics(cpu)
        selected_gpu: Component | None
        gpu_check = None
        if igpu_has is True:
            # The CPU documents integrated graphics, so no discrete card is
            # required and none is added to the build or its price.
            selected_gpu = None
        else:
            # A discrete GPU is the only confirmed graphics path when the CPU
            # has no iGPU or when the catalog does not document one.
            if not gpus:
                rejected.append(Rejection("missing_required", "gpu"))
                continue
            selected_gpu = gpus[0]
            gpu_check = check_gpu(selected_gpu)
            if gpu_check.status == CompatStatus.INCOMPATIBLE:
                rejected.append(Rejection("incompatible", gpu_check.reason or "gpu"))
                continue

        for motherboard in motherboards:
            if stop:
                break
            cpu_motherboard = check_cpu_motherboard(cpu, motherboard)
            if cpu_motherboard.status == CompatStatus.INCOMPATIBLE:
                rejected.append(
                    Rejection("incompatible", cpu_motherboard.reason or "cpu-motherboard")
                )
                continue

            for ram in rams:
                if stop:
                    break
                ram_result = check_ram(motherboard, (ram,))
                if ram_result.status == CompatStatus.INCOMPATIBLE:
                    rejected.append(Rejection("incompatible", ram_result.reason or "ram"))
                    continue

                for storage in storages:
                    if stop:
                        break
                    # Try all coolers and cases (deterministic order - first found)
                    for cooler in coolers:
                        if stop:
                            break
                        cooler_check = check_cooler(cpu, cooler)
                        if cooler_check.status == CompatStatus.INCOMPATIBLE:
                            rejected.append(
                                Rejection("incompatible", cooler_check.reason or "cooler")
                            )
                            continue
                        for case in cases:
                            if stop:
                                break
                            case_check = check_case(motherboard, case)
                            if case_check.status == CompatStatus.INCOMPATIBLE:
                                rejected.append(
                                    Rejection("incompatible", case_check.reason or "case")
                                )
                                continue
                            for psu in psus:
                                combos += 1
                                if max_combos > 0 and combos > max_combos:
                                    limit_reached = True
                                    stop = True
                                    break

                                power_components = _power_components(
                                    cpu=cpu,
                                    motherboard=motherboard,
                                    ram=ram,
                                    storage=storage,
                                    gpu=selected_gpu,
                                    cooler=cooler,
                                    case=case,
                                )
                                psu_assessment = evaluate_psu_adequacy(psu, power_components)
                                if psu_assessment.adequacy == PsuAdequacy.INSUFFICIENT:
                                    rejected.append(
                                        Rejection("psu_insufficient", psu_assessment.reason)
                                    )
                                    continue

                                checks = [
                                    RuleCheck.from_compat("cpu_motherboard", cpu_motherboard),
                                    RuleCheck.from_compat("ram", ram_result),
                                    RuleCheck.from_compat("cooler", cooler_check),
                                    RuleCheck.from_compat("case", case_check),
                                ]
                                if gpu_check is not None:
                                    checks.append(RuleCheck.from_compat("gpu", gpu_check))
                                checks = tuple(checks)
                                compatibility = (
                                    CompatStatus.UNKNOWN
                                    if any(check.status == CompatStatus.UNKNOWN for check in checks)
                                    else CompatStatus.CONFIRMED
                                )
                                notes = tuple(
                                    check.reason
                                    for check in checks
                                    if check.status == CompatStatus.UNKNOWN
                                    and check.reason is not None
                                )

                                selected_components = [
                                    component
                                    for component in (
                                        cpu,
                                        motherboard,
                                        ram,
                                        storage,
                                        selected_gpu,
                                        cooler,
                                        case,
                                        psu,
                                    )
                                    if component is not None
                                ]
                                (
                                    total,
                                    known_subtotal,
                                    missing_prices,
                                    stale_prices,
                                    incomparable_prices,
                                ) = _calculate_costs(
                                    catalog,
                                    selected_components,
                                    request.currency,
                                )
                                financial_status = _financial_status(total, request.budget_cents)
                                spec_conflict_ids = tuple(
                                    component.id
                                    for component in selected_components
                                    if component.spec_conflicts
                                )
                                recommendation_status = _recommendation_status(
                                    compatibility=compatibility,
                                    psu_adequacy_sufficient=(
                                        psu_assessment.adequacy
                                        in (PsuAdequacy.CONFIRMED, PsuAdequacy.ADEQUATE_BY_MODEL)
                                    ),
                                    total=total,
                                    financial_status=financial_status,
                                    missing_prices=missing_prices,
                                    stale_prices=stale_prices,
                                    incomparable_prices=incomparable_prices,
                                    spec_conflict_ids=spec_conflict_ids,
                                )

                                build_id = "|".join(
                                    component.id for component in selected_components
                                )
                                configs.append(
                                    BuildConfig(
                                        id=build_id,
                                        cpu=cpu,
                                        motherboard=motherboard,
                                        ram=(ram,),
                                        storage=(storage,),
                                        gpu=selected_gpu,
                                        psu=psu,
                                        cooler=cooler,
                                        case=case,
                                        compatibility=compatibility,
                                        compatibility_notes=notes,
                                        total=total,
                                        currency=request.currency,
                                        financial_status=financial_status,
                                        psu_assessment=psu_assessment,
                                        checks=checks,
                                        known_subtotal=known_subtotal,
                                        missing_price_component_ids=missing_prices,
                                        stale_price_component_ids=stale_prices,
                                        incomparable_price_component_ids=incomparable_prices,
                                        spec_conflict_component_ids=spec_conflict_ids,
                                        recommendation_status=recommendation_status,
                                    )
                                )

    ranked = rank_configs(configs, prefer_lower_price=request.prefer_lower_price)
    return GenerationResult(
        configs=ranked,
        rejected=tuple(rejected),
        limit_reached=limit_reached,
    )
