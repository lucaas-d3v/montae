from __future__ import annotations

from app.catalog.catalog import Catalog
from app.compatibility.rules import (
    check_cpu_motherboard,
    check_psu,
    check_ram,
    measure_power_draw_watts,
)
from app.domain.component import Component
from app.domain.enums import CompatStatus, ComponentType, Currency, FinancialStatus
from app.domain.mount import MountRequest
from app.domain.price import Money
from app.mounting.build import BuildConfig, GenerationResult, Rejection
from app.mounting.errors import UnsupportedMountOptionError
from app.mounting.ranking import rank_configs

DEFAULT_MAX_COMBOS = 1000
_REQUIRED_ORDER = (
    ComponentType.CPU,
    ComponentType.MOTHERBOARD,
    ComponentType.RAM,
    ComponentType.STORAGE,
    ComponentType.PSU,
)


def _group_candidates(catalog: Catalog) -> dict[ComponentType, list[Component]]:
    groups: dict[ComponentType, list[Component]] = {
        component_type: [] for component_type in ComponentType
    }
    for component in catalog.components:
        groups[component.component_type].append(component)
    return groups


def _calculate_total(
    catalog: Catalog,
    components: list[Component],
    currency: Currency,
) -> Money | None:
    total_cents = 0
    seen: set[str] = set()

    for component in components:
        if component.id in seen:
            continue
        seen.add(component.id)
        price = catalog.price_for(component.id, currency)
        if price is None:
            return None
        total_cents += price.price_cents

    return Money(total_cents, currency)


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

    # The legacy engine always chose the first optional component. Preserve
    # that deterministic behavior and document it as a current limitation.
    gpu = gpus[0] if gpus else None
    cooler = coolers[0] if coolers else None
    case = cases[0] if cases else None

    configs: list[BuildConfig] = []
    rejected: list[Rejection] = []
    combos = 0
    limit_reached = False
    stop = False

    for cpu in cpus:
        if stop:
            break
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
                    for psu in psus:
                        combos += 1
                        if max_combos > 0 and combos > max_combos:
                            limit_reached = True
                            stop = True
                            break

                        power_estimate = measure_power_draw_watts(
                            _power_components(
                                cpu=cpu,
                                motherboard=motherboard,
                                ram=ram,
                                storage=storage,
                                gpu=gpu,
                                cooler=cooler,
                                case=case,
                            )
                        )
                        psu_result = check_psu(psu, power_estimate)
                        if psu_result.status == CompatStatus.INCOMPATIBLE:
                            rejected.append(Rejection("incompatible", psu_result.reason or "psu"))
                            continue

                        checks = (cpu_motherboard, ram_result, psu_result)
                        compatibility = (
                            CompatStatus.UNKNOWN
                            if any(check.status == CompatStatus.UNKNOWN for check in checks)
                            else CompatStatus.CONFIRMED
                        )
                        notes = tuple(
                            check.reason
                            for check in checks
                            if check.status == CompatStatus.UNKNOWN and check.reason is not None
                        )

                        total = _calculate_total(
                            catalog,
                            [
                                component
                                for component in (
                                    cpu,
                                    motherboard,
                                    gpu,
                                    psu,
                                    cooler,
                                    case,
                                    ram,
                                    storage,
                                )
                                if component is not None
                            ],
                            request.currency,
                        )
                        financial_status = _financial_status(total, request.budget_cents)

                        build_id = "|".join((cpu.id, motherboard.id, ram.id, storage.id, psu.id))
                        configs.append(
                            BuildConfig(
                                id=build_id,
                                cpu=cpu,
                                motherboard=motherboard,
                                ram=(ram,),
                                storage=(storage,),
                                gpu=gpu,
                                psu=psu,
                                cooler=cooler,
                                case=case,
                                compatibility=compatibility,
                                compatibility_notes=notes,
                                total=total,
                                currency=request.currency,
                                financial_status=financial_status,
                            )
                        )

    ranked = rank_configs(configs, prefer_lower_price=request.prefer_lower_price)
    return GenerationResult(
        configs=ranked,
        rejected=tuple(rejected),
        limit_reached=limit_reached,
    )
