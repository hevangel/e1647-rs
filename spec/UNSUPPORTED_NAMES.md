# Unsupported predefined-name inventory (E0405/E0419)

This is the reproducible static inventory required by DOC-01. It lists
the finite E0419 registries and every source emission site of E0405
and E0419, grouped by source, and maps each entry to its owning task
in [REMAINING_WORK.md](REMAINING_WORK.md) or to an explicit non-goal.
STD-* mappings are candidate backlog items, not committed work;
"non-goal/defensive" marks a closed boundary that needs a new product
decision before it becomes an implementation task. This is a
completion checklist for LANG-11; EX-06's current expression-taking
forms and index bindings are verified by the list-query fixtures.
conformance or runtime-exhaustive coverage.

## Source and commit basis

- Last commit that changed any scanned source file: `f1e9b2bcf01591c1dce034e4753620399f184957`.
  Documentation-only commits after this basis do not change the
  inventory; a source change requires a deliberate regeneration.
- The generator verifies that the working tree copies of the scanned
  files still match that basis; otherwise it stops and asks for an
  updated inventory rather than silently mixing revisions.
- `src/interp.rs` blob at this basis: `04264e4eb331792b4dadfd48606f7435173bebe1`.
- `src/builtins.rs` blob at this basis: `2b052fa722b97b07543bbef79d14148aae8114eb`.
- `src/tables.rs` blob at this basis: `df6f2f80070f56acb1661650877bb033c61cbc2e`.
- Regenerate exactly with: `python3 scripts/unsupported_names.py --write`.
- Verify the checked-in file with: `python3 scripts/unsupported_names.py --check`.
  Use `--basis <commit>` only when intentionally re-basing the inventory;
  the output then records that commit and the scan must match it.

## What the scan proves — and what it does not

The scan reads string literals and the two registries in the current
source files. It proves:

- `UNIMPLEMENTED_2019` contains 70 names (70 expected at this
  basis), each with its clause and, where the plan states a signature,
  an arity check. `n..*` means no upper arity is claimed.
  They map to LANG-14 (4), LANG-16 (4), LANG-17 (1), STD-04 (61).
- `RECOGNIZED_REFLECTION_TYPES` contains 43 construction
  stubs: 39 clause 32.1 names mapped to STD-04 and four clause 32.2
  iterator names mapped to STD-05.
- There are 13 E0405 emission sites and 8 E0419
  emission sites. One E0419 site is the table dispatcher; two are open
  configuration-category/option sites; the rest are named below.

It does **not** prove runtime exhaustiveness. E0405 sites are open
fallbacks: source does not contain a finite list of every name that can
reach them. A user method of the same name wins, a wrong arity can
report E0402 before E0419, and other unsupported forms use other
diagnostics or E0401. Some E0405 arms are defensive for the current
closed builtin set. The inventory therefore lists **sites** for E0405
and only expands names where the source has a finite registry or arm.
Do not treat the absence of a name here as proof of support, and do not
treat every open fallback as reachable with an arbitrary name.

## Emission sites by source

### `src/interp.rs`

| Line | Code | Function | Surface | Owner / classification |
| --- | --- | --- | --- | --- |
| 8302 | E0405 | `call_builtin` | A recognized builtin with neither an implementation nor a table entry | Non-goal/defensive: every current BUILTIN_ROUTINES name is implemented, handled before call_builtin, or in UNIMPLEMENTED_2019. Reaching this is a dispatch defect, not a standard-name backlog item. |
| 8401 | E0405 | `call_annotation_type_method` | Any method on @T outside the clause 35.4 API names | Non-goal for arbitrary unknown names; LANG-17 replaced the four recognized clause 35.4 stubs with values or E0402 diagnostics. |
| 8511 | E0419 | `unimplemented_2019` | Every name in UNIMPLEMENTED_2019 with compatible arity | Mapped per entry in the table below |
| 8893 | E0419 | `set_runtime_config` | Any set_config/set_config_max category other than cover | COV-07; LANG-16 owns the four named coverage-configuration routines |
| 8993 | E0419 | `set_runtime_config` | Any unsupported cover option keyword | COV-07; LANG-16 owns the four named coverage-configuration routines |
| 9091 | E0405 | `call_covers_method` | Any covers.* method outside the implemented sampling/grade subset | LANG-16 for the remaining standard coverage surface (with COV-07); non-goal for arbitrary unknown names. |
| 9213 | E0405 | `call_files_method` | Any files.* method other than the E0419-dispatched names | LANG-11 for the remaining Part 2 library (flush_log_file is implemented); non-goal for arbitrary unknown names. |
| 9304 | E0419 | `call_set_check` | The ERROR_AUTOMATIC check effect | LANG-15 |
| 9639 | E0419 | `call_instance_iterator_method` | skip_field / skip_instance / with_ports | STD-05 |
| 9644 | E0405 | `call_instance_iterator_method` | Any instance_iterator method outside the implemented 32.2 subset | STD-05 for the remaining standard iterator surface; non-goal for arbitrary unknown names. |
| 9890 | E0405 | `call_instance_path_item_method` | Any instance_path_item method outside the implemented accessors | STD-05; non-goal for arbitrary unknown names. |
| 10023 | E0405 | `call_sync_method` | Any unknown method on semaphore, rdv_semaphore or locker | Non-goal: the implemented clause 33 surface is a deliberate scope boundary (semaphores are not deferred work). |
| 10590 | E0419 | `call_table_manager_method` | read_table_from_excel / read_all_tables_from_excel | STD-02 |
| 10625 | E0405 | `call_table_manager_method` | Any table_manager method outside the implemented 32.3 subset | LANG-11; the two Excel readers are STD-02; non-goal for arbitrary unknown names. |
| 10920 | E0405 | `call_table_value_method` | Any table method outside the implemented 32.3 subset | LANG-11; non-goal for arbitrary unknown names. |
| 11009 | E0405 | `call_table_row_value_method` | Any table_row method outside the implemented 32.3 subset | LANG-11; non-goal for arbitrary unknown names. |
| 16015 | E0405 | `call_hdl` | An hdl_* name with no implementation | Non-goal/defensive: BUILTIN_ROUTINES admits only the five implemented hdl_* names, so an arbitrary suffix does not reach this arm. |
| 16672 | E0405 | `eval_inner` | Any list pseudo-method outside the implemented clause 27 subset | LANG-11 for remaining standard list names; non-goal for arbitrary unknown names. EX-06 verified the expression-taking forms and implicit index bindings present in the current subset. |
| 16683 | E0405 | `eval_inner` | Any set pseudo-method outside the implemented clause 28.5 subset | LANG-11; non-goal for arbitrary unknown names. |
| 17258 | E0419 | `eval_inner` | Construction of every RECOGNIZED_REFLECTION_TYPES name | STD-04, except the four 32.2 iterator types in STD-05 |

### `src/tables.rs`

| Line | Code | Function | Surface | Owner / classification |
| --- | --- | --- | --- | --- |
| 1267 | E0419 | `expand_from_data` | The table-operator form excel_to_table(...) | STD-02 |

## Fixed non-table E0419 names

These names have direct E0419 arms outside the table.

| Name | Clause | Site | Task |
| --- | --- | --- | --- |
| `ERROR_AUTOMATIC` | 16.3.6 | `src/interp.rs:9304` | LANG-15 |
| `skip_field` | 32.2 | `src/interp.rs:9639` | STD-05 |
| `skip_instance` | 32.2 | `src/interp.rs:9639` | STD-05 |
| `with_ports` | 32.2 | `src/interp.rs:9639` | STD-05 |
| `read_table_from_excel` | 32.3 | `src/interp.rs:10590` | STD-02 |
| `read_all_tables_from_excel` | 32.3 | `src/interp.rs:10590` | STD-02 |
| `excel_to_table` | 26.3 | `src/tables.rs:1267` | STD-02 |

## `UNIMPLEMENTED_2019` entries

Source: `src/interp.rs`, the `UNIMPLEMENTED_2019` table. A compatible
arity reaches E0419; an incompatible arity reaches E0402. A user
method of the same name takes precedence.

| Name | Clause | Arity | Site | Task |
| --- | --- | --- | --- | --- |
| `rerun` | 28.3.5.1 | 0 | `src/interp.rs:1343` | LANG-14 |
| `do_bind_unit` | 9.13.5-9.13.12 | 2 | `src/interp.rs:1347` | LANG-14 |
| `connect` | 9.13.5-9.13.12 | 1 | `src/interp.rs:1348` | LANG-14 |
| `remap_hdl_path` | 9.13.5-9.13.12 | 1 | `src/interp.rs:1349` | LANG-14 |
| `set_per_inst_for_struct` | 14.9.15-14.9.17 | 2 | `src/interp.rs:1351` | LANG-16 |
| `set_unicov_hier` | 14.9.15-14.9.17 | 2 | `src/interp.rs:1352` | LANG-16 |
| `set_cross_instance_collection` | 14.9.15-14.9.17 | 3 | `src/interp.rs:1353` | LANG-16 |
| `get_top_size_items` | 14.9.15-14.9.17 | 1 | `src/interp.rs:1354` | LANG-16 |
| `swap` | 19.1 | 1 | `src/interp.rs:1357` | LANG-17 |
| `is_contained_in` | 32.1.2.3 | 0..* | `src/interp.rs:1370` | STD-04 |
| `is_instance_of_me` | 32.1.2.3 | 0..* | `src/interp.rs:1371` | STD-04 |
| `is_static` | 32.1.2.5.2 | 0..* | `src/interp.rs:1373` | STD-04 |
| `was_generated` | 32.1.2.5.4 | 0..* | `src/interp.rs:1377` | STD-04 |
| `was_reduced` | 32.1.2.5.4 | 0..* | `src/interp.rs:1378` | STD-04 |
| `get_range` | 32.1.2.5.4 | 0..* | `src/interp.rs:1379` | STD-04 |
| `rgf_assign_value` | 32.1.2.5.4 | 0..* | `src/interp.rs:1380` | STD-04 |
| `rgf_assign_value_unsafe` | 32.1.2.5.4 | 0..* | `src/interp.rs:1381` | STD-04 |
| `get_triggering_event` | 32.1.2.5.8-32.1.2.5.10 | 0..* | `src/interp.rs:1383` | STD-04 |
| `get_triggering_event_string` | 32.1.2.5.8-32.1.2.5.10 | 0..* | `src/interp.rs:1388` | STD-04 |
| `on_method` | 32.1.2.5.11 | 0..* | `src/interp.rs:1394` | STD-04 |
| `get_check_actions` | 32.1.2.5.13 | 0..* | `src/interp.rs:1397` | STD-04 |
| `get_relevant_check_actions` | 32.1.2.5.13 | 0..* | `src/interp.rs:1398` | STD-04 |
| `get_methods` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1405` | STD-04 |
| `get_declared_methods` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1406` | STD-04 |
| `get_method` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1411` | STD-04 |
| `get_base_interfaces` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1412` | STD-04 |
| `get_direct_sub_interfaces` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1417` | STD-04 |
| `get_all_sub_interfaces` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1422` | STD-04 |
| `get_implementors` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1427` | STD-04 |
| `get_declaring_interface` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1428` | STD-04 |
| `get_result_type` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1433` | STD-04 |
| `get_parameters` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1434` | STD-04 |
| `get_implementing_methods` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1435` | STD-04 |
| `invoke` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1440` | STD-04 |
| `invoke_unsafe` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1441` | STD-04 |
| `get_interfaces` | 32.1.2.8.5 | 0..* | `src/interp.rs:1443` | STD-04 |
| `get_set_of_values` | 32.1.2.10 | 0..* | `src/interp.rs:1447` | STD-04 |
| `get_full_set_of_values` | 32.1.2.10 | 0..* | `src/interp.rs:1448` | STD-04 |
| `get_bit_size_modified` | 32.1.2.10 | 1 | `src/interp.rs:1449` | STD-04 |
| `get_range_string` | 32.1.2.10 | 0..* | `src/interp.rs:1450` | STD-04 |
| `is_longint` | 32.1.2.10 | 0..* | `src/interp.rs:1451` | STD-04 |
| `get_implementing_struct` | 32.1.2.10 | 0..* | `src/interp.rs:1452` | STD-04 |
| `get_type` | 32.1.2.14 | 0..* | `src/interp.rs:1454` | STD-04 |
| `get_template_parameter` | 32.1.2.14 | 0..* | `src/interp.rs:1455` | STD-04 |
| `get_value` | 32.1.2.14 | 0..* | `src/interp.rs:1456` | STD-04 |
| `get_annotation_type_by_name` | 32.1.2.17 | 0..* | `src/interp.rs:1459` | STD-04 |
| `get_template_type_by_name` | 32.1.2.17 | 0..* | `src/interp.rs:1464` | STD-04 |
| `get_template_by_name` | 32.1.2.17 | 0..* | `src/interp.rs:1465` | STD-04 |
| `get_template_interface_by_name` | 32.1.2.17 | 0..* | `src/interp.rs:1466` | STD-04 |
| `get_user_template_types` | 32.1.2.17 | 0..* | `src/interp.rs:1471` | STD-04 |
| `get_user_templates` | 32.1.2.17 | 0..* | `src/interp.rs:1472` | STD-04 |
| `get_source_lines_count` | 32.1.3 | 0..* | `src/interp.rs:1474` | STD-04 |
| `get_added_interfaces` | 32.1.3 | 0..* | `src/interp.rs:1475` | STD-04 |
| `get_exact_subtype` | 32.1.3 | 0..* | `src/interp.rs:1476` | STD-04 |
| `get_instance_layers` | 32.1.3 | 0..* | `src/interp.rs:1477` | STD-04 |
| `get_layers` | 32.1.3 | 0..* | `src/interp.rs:1478` | STD-04 |
| `get_template_layer` | 32.1.3 | 0..* | `src/interp.rs:1479` | STD-04 |
| `get_actual_importer` | 32.1.3 | 0..* | `src/interp.rs:1480` | STD-04 |
| `is_top_module` | 32.1.3 | 0..* | `src/interp.rs:1481` | STD-04 |
| `get_full_file_name` | 32.1.3 | 0..* | `src/interp.rs:1482` | STD-04 |
| `get_file_age` | 32.1.3 | 0..* | `src/interp.rs:1483` | STD-04 |
| `value_to_type` | 32.1.4 | 2 | `src/interp.rs:1485` | STD-04 |
| `eval_exp_string` | 32.1.4 | 1 | `src/interp.rs:1486` | STD-04 |
| `insert_list_element` | 32.1.4 | 0..* | `src/interp.rs:1487` | STD-04 |
| `insert_list_element_unsafe` | 32.1.4 | 0..* | `src/interp.rs:1488` | STD-04 |
| `delete_list_element` | 32.1.4 | 0..* | `src/interp.rs:1489` | STD-04 |
| `delete_list_element_unsafe` | 32.1.4 | 0..* | `src/interp.rs:1490` | STD-04 |
| `get_field_of_unit_instance` | 32.1.4.6 | 1 | `src/interp.rs:1491` | STD-04 |
| `get_list_indices_of_unit_instance` | 32.1.4.6 | 1 | `src/interp.rs:1492` | STD-04 |
| `get_list_index_of_unit_instance` | 32.1.4.6 | 1 | `src/interp.rs:1493` | STD-04 |

## Recognized reflection-type construction stubs

Source: `src/builtins.rs`, `RECOGNIZED_REFLECTION_TYPES`; construction
dispatches through `src/interp.rs` and reports E0419. The four 32.2
iterator names belong to STD-05; the remaining 32.1 names belong to
the STD-04 reflection model.

| Name | Clause | Site | Task |
| --- | --- | --- | --- |
| `rf_object` | 32.1.2.3 | `src/builtins.rs:171` | STD-04 |
| `rf_struct` | 32.1.2.3 | `src/builtins.rs:172` | STD-04 |
| `rf_interface` | 32.1.2.3 | `src/builtins.rs:173` | STD-04 |
| `rf_struct_member` | 32.1.2.5.2 | `src/builtins.rs:175` | STD-04 |
| `rf_range_generated_field` | 32.1.2.5.4 | `src/builtins.rs:176` | STD-04 |
| `rf_on_method` | 32.1.2.5.8-32.1.2.5.10 | `src/builtins.rs:177` | STD-04 |
| `rf_on_event_method` | 32.1.2.5.8-32.1.2.5.10 | `src/builtins.rs:178` | STD-04 |
| `rf_on_event_path_method` | 32.1.2.5.8-32.1.2.5.10 | `src/builtins.rs:179` | STD-04 |
| `rf_event` | 32.1.2.5.11 | `src/builtins.rs:180` | STD-04 |
| `rf_check` | 32.1.2.5.13 | `src/builtins.rs:181` | STD-04 |
| `rf_interface_member` | 32.1.2.6-32.1.2.7 | `src/builtins.rs:183` | STD-04 |
| `rf_interface_method` | 32.1.2.6-32.1.2.7 | `src/builtins.rs:184` | STD-04 |
| `rf_like_struct` | 32.1.2.8.5 | `src/builtins.rs:186` | STD-04 |
| `rf_scalar` | 32.1.2.10 | `src/builtins.rs:188` | STD-04 |
| `rf_numeric` | 32.1.2.10 | `src/builtins.rs:189` | STD-04 |
| `rf_custom_numeric` | 32.1.2.10 | `src/builtins.rs:190` | STD-04 |
| `rf_annotation` | 32.1.2.13 | `src/builtins.rs:192` | STD-04 |
| `rf_non_repeatable_annotation` | 32.1.2.13 | `src/builtins.rs:193` | STD-04 |
| `rf_repeatable_annotation` | 32.1.2.13 | `src/builtins.rs:194` | STD-04 |
| `rf_template_type` | 32.1.2.14 | `src/builtins.rs:196` | STD-04 |
| `rf_template` | 32.1.2.14 | `src/builtins.rs:197` | STD-04 |
| `rf_template_instance` | 32.1.2.14 | `src/builtins.rs:198` | STD-04 |
| `rf_template_interface` | 32.1.2.14 | `src/builtins.rs:199` | STD-04 |
| `rf_template_interface_instance` | 32.1.2.14 | `src/builtins.rs:200` | STD-04 |
| `rf_template_numeric` | 32.1.2.14 | `src/builtins.rs:201` | STD-04 |
| `rf_template_numeric_instance` | 32.1.2.14 | `src/builtins.rs:202` | STD-04 |
| `rf_template_parameter` | 32.1.2.14 | `src/builtins.rs:203` | STD-04 |
| `rf_type_template_parameter` | 32.1.2.14 | `src/builtins.rs:204` | STD-04 |
| `rf_value_template_parameter` | 32.1.2.14 | `src/builtins.rs:205` | STD-04 |
| `rf_template_instance_parameter` | 32.1.2.14 | `src/builtins.rs:206` | STD-04 |
| `rf_type_template_instance_parameter` | 32.1.2.14 | `src/builtins.rs:207` | STD-04 |
| `rf_value_template_instance_parameter` | 32.1.2.14 | `src/builtins.rs:208` | STD-04 |
| `rf_manager` | 32.1.2.17 | `src/builtins.rs:210` | STD-04 |
| `rf_definition_element` | 32.1.3 | `src/builtins.rs:212` | STD-04 |
| `rf_struct_layer` | 32.1.3 | `src/builtins.rs:213` | STD-04 |
| `rf_template_layer` | 32.1.3 | `src/builtins.rs:214` | STD-04 |
| `rf_template_instance_layer` | 32.1.3 | `src/builtins.rs:215` | STD-04 |
| `rf_module` | 32.1.3 | `src/builtins.rs:216` | STD-04 |
| `rf_type` | 32.1.4 | `src/builtins.rs:218` | STD-04 |
| `instance_path_item` | 32.2 | `src/builtins.rs:222` | STD-05 |
| `unit_instance_iterator` | 32.2 | `src/builtins.rs:223` | STD-05 |
| `unit_and_port_instance_iterator` | 32.2 | `src/builtins.rs:224` | STD-05 |
| `port_instance_iterator` | 32.2 | `src/builtins.rs:225` | STD-05 |

## Related stubs outside this scan

These are deliberately not counted as E0405/E0419 entries, but they
belong to the same completion work:
`covers.get_ucd_path()` returns an empty string (COV-11);
`table_row.get_excel_file_name()`/`get_excel_sheet_name()` return empty
strings (STD-02). This inventory does not claim to enumerate every
other diagnostic or approximation in the repository.
