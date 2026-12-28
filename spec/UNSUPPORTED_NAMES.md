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

- Last commit that changed any scanned source file: `b8efc454babde83308cd82c1808d405337244743`.
  Documentation-only commits after this basis do not change the
  inventory; a source change requires a deliberate regeneration.
- The generator verifies that the working tree copies of the scanned
  files still match that basis; otherwise it stops and asks for an
  updated inventory rather than silently mixing revisions.
- `src/interp.rs` blob at this basis: `ff05a63094c9f364bd6f8dbf83ec4f04c2252802`.
- `src/builtins.rs` blob at this basis: `bfd099c3c1fb0a7afc175c23772197a42c2d7eae`.
- `src/tables.rs` blob at this basis: `0c6c9f9904141059c4a76ad21642400de8223de7`.
- Regenerate exactly with: `python3 scripts/unsupported_names.py --write`.
- Verify the checked-in file with: `python3 scripts/unsupported_names.py --check`.
  Use `--basis <commit>` only when intentionally re-basing the inventory;
  the output then records that commit and the scan must match it.

## What the scan proves — and what it does not

The scan reads string literals and the two registries in the current
source files. It proves:

- `UNIMPLEMENTED_2019` contains 62 names (62 expected at this
  basis), each with its clause and, where the plan states a signature,
  an arity check. `n..*` means no upper arity is claimed.
  They map to LANG-17 (1), STD-04 (61).
- `RECOGNIZED_REFLECTION_TYPES` contains 43 construction
  stubs: 39 clause 32.1 names mapped to STD-04 and four clause 32.2
  iterator names mapped to STD-05.
- There are 13 E0405 emission sites and 7 E0419
  emission sites. One E0419 site is the table dispatcher; three are open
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
| 11635 | E0405 | `call_builtin` | A recognized builtin with neither an implementation nor a table entry | Non-goal/defensive: every current BUILTIN_ROUTINES name is implemented, handled before call_builtin, or in UNIMPLEMENTED_2019. Reaching this is a dispatch defect, not a standard-name backlog item. |
| 11734 | E0405 | `call_annotation_type_method` | Any method on @T outside the clause 35.4 API names | Non-goal for arbitrary unknown names; LANG-17 replaced the four recognized clause 35.4 stubs with values or E0402 diagnostics. |
| 11838 | E0419 | `unimplemented_2019` | Every name in UNIMPLEMENTED_2019 with compatible arity | Mapped per entry in the table below |
| 12749 | E0419 | `set_runtime_config` | Any set_config/set_config_max category other than cover, print or memory | Non-goal/defensive: COV-07 implemented print and memory and keeps other categories diagnosed; the LANG-16 coverage-configuration routines are separate covers.* calls |
| 12850 | E0419 | `set_runtime_config` | Any unsupported cover option keyword | Non-goal/defensive: COV-07 keeps unknown options diagnosed; the LANG-16 coverage-configuration routines are separate covers.* calls |
| 13021 | E0419 | `set_auxiliary_config` | Any print option other than radix or memory option other than gc_threshold | Non-goal/defensive: COV-07 implemented print radix and memory gc_threshold and keeps other options diagnosed |
| 13189 | E0405 | `call_covers_method` | Any covers.* method outside the implemented sampling, grade and hierarchy-configuration subset | Non-goal for arbitrary unknown names; LANG-16 implemented the four named 14.9.15-14.9.17 coverage-configuration routines. |
| 13669 | E0405 | `call_files_method` | Any files.* method other than the E0419-dispatched names | LANG-11: flush_log_file and the read-only file queries (file_exists, file_is_dir, file_is_regular, file_is_link, file_is_readable, file_is_writable, file_size, file_extension) are implemented; the file-mutating names in builtins::FILES_NON_GOAL report E0540 (non-goal); non-goal for arbitrary unknown names. |
| 13760 | E0419 | `call_set_check` | The ERROR_AUTOMATIC check effect | LANG-15 |
| 14094 | E0419 | `call_instance_iterator_method` | skip_field / skip_instance / with_ports | STD-05 |
| 14099 | E0405 | `call_instance_iterator_method` | Any instance_iterator method outside the implemented 32.2 subset | STD-05 for the remaining standard iterator surface; non-goal for arbitrary unknown names. |
| 14345 | E0405 | `call_instance_path_item_method` | Any instance_path_item method outside the implemented accessors | STD-05; non-goal for arbitrary unknown names. |
| 14478 | E0405 | `call_sync_method` | Any unknown method on semaphore, rdv_semaphore or locker | Non-goal: the implemented clause 33 surface is a deliberate scope boundary (semaphores are not deferred work). |
| 15085 | E0405 | `call_table_manager_method` | Any table_manager method outside the implemented 32.3 subset | LANG-11; non-goal for arbitrary unknown names. |
| 15406 | E0405 | `call_table_value_method` | Any table method outside the implemented 32.3 subset | LANG-11; non-goal for arbitrary unknown names. |
| 15498 | E0405 | `call_table_row_value_method` | Any table_row method outside the implemented 32.3 subset | LANG-11; non-goal for arbitrary unknown names. |
| 21526 | E0405 | `call_hdl` | An hdl_* name with no implementation | Non-goal/defensive: BUILTIN_ROUTINES admits only the six implemented hdl_* names, so an arbitrary suffix does not reach this arm. |
| 22242 | E0405 | `eval_inner` | Any list pseudo-method outside the implemented clause 27 subset | LANG-11 for remaining standard list names; non-goal for arbitrary unknown names. EX-06 verified the expression-taking forms and implicit index bindings present in the current subset. |
| 22253 | E0405 | `eval_inner` | Any set pseudo-method outside the implemented clause 28.5 subset | LANG-11; non-goal for arbitrary unknown names. |
| 22963 | E0419 | `eval_inner` | Construction of every RECOGNIZED_REFLECTION_TYPES name | STD-04, except the four 32.2 iterator types in STD-05 |

## Fixed non-table E0419 names

These names have direct E0419 arms outside the table.

| Name | Clause | Site | Task |
| --- | --- | --- | --- |
| `ERROR_AUTOMATIC` | 16.3.6 | `src/interp.rs:13760` | LANG-15 |
| `skip_field` | 32.2 | `src/interp.rs:14094` | STD-05 |
| `skip_instance` | 32.2 | `src/interp.rs:14094` | STD-05 |
| `with_ports` | 32.2 | `src/interp.rs:14094` | STD-05 |

## `UNIMPLEMENTED_2019` entries

Source: `src/interp.rs`, the `UNIMPLEMENTED_2019` table. A compatible
arity reaches E0419; an incompatible arity reaches E0402. A user
method of the same name takes precedence.

| Name | Clause | Arity | Site | Task |
| --- | --- | --- | --- | --- |
| `swap` | 19.1 | 1 | `src/interp.rs:1871` | LANG-17 |
| `is_contained_in` | 32.1.2.3 | 0..* | `src/interp.rs:1884` | STD-04 |
| `is_instance_of_me` | 32.1.2.3 | 0..* | `src/interp.rs:1885` | STD-04 |
| `is_static` | 32.1.2.5.2 | 0..* | `src/interp.rs:1887` | STD-04 |
| `was_generated` | 32.1.2.5.4 | 0..* | `src/interp.rs:1891` | STD-04 |
| `was_reduced` | 32.1.2.5.4 | 0..* | `src/interp.rs:1892` | STD-04 |
| `get_range` | 32.1.2.5.4 | 0..* | `src/interp.rs:1893` | STD-04 |
| `rgf_assign_value` | 32.1.2.5.4 | 0..* | `src/interp.rs:1894` | STD-04 |
| `rgf_assign_value_unsafe` | 32.1.2.5.4 | 0..* | `src/interp.rs:1895` | STD-04 |
| `get_triggering_event` | 32.1.2.5.8-32.1.2.5.10 | 0..* | `src/interp.rs:1897` | STD-04 |
| `get_triggering_event_string` | 32.1.2.5.8-32.1.2.5.10 | 0..* | `src/interp.rs:1902` | STD-04 |
| `on_method` | 32.1.2.5.11 | 0..* | `src/interp.rs:1908` | STD-04 |
| `get_check_actions` | 32.1.2.5.13 | 0..* | `src/interp.rs:1911` | STD-04 |
| `get_relevant_check_actions` | 32.1.2.5.13 | 0..* | `src/interp.rs:1912` | STD-04 |
| `get_methods` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1919` | STD-04 |
| `get_declared_methods` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1920` | STD-04 |
| `get_method` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1925` | STD-04 |
| `get_base_interfaces` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1926` | STD-04 |
| `get_direct_sub_interfaces` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1931` | STD-04 |
| `get_all_sub_interfaces` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1936` | STD-04 |
| `get_implementors` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1941` | STD-04 |
| `get_declaring_interface` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1942` | STD-04 |
| `get_result_type` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1947` | STD-04 |
| `get_parameters` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1948` | STD-04 |
| `get_implementing_methods` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1949` | STD-04 |
| `invoke` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1954` | STD-04 |
| `invoke_unsafe` | 32.1.2.6-32.1.2.7 | 0..* | `src/interp.rs:1955` | STD-04 |
| `get_interfaces` | 32.1.2.8.5 | 0..* | `src/interp.rs:1957` | STD-04 |
| `get_set_of_values` | 32.1.2.10 | 0..* | `src/interp.rs:1961` | STD-04 |
| `get_full_set_of_values` | 32.1.2.10 | 0..* | `src/interp.rs:1962` | STD-04 |
| `get_bit_size_modified` | 32.1.2.10 | 1 | `src/interp.rs:1963` | STD-04 |
| `get_range_string` | 32.1.2.10 | 0..* | `src/interp.rs:1964` | STD-04 |
| `is_longint` | 32.1.2.10 | 0..* | `src/interp.rs:1965` | STD-04 |
| `get_implementing_struct` | 32.1.2.10 | 0..* | `src/interp.rs:1966` | STD-04 |
| `get_type` | 32.1.2.14 | 0..* | `src/interp.rs:1968` | STD-04 |
| `get_template_parameter` | 32.1.2.14 | 0..* | `src/interp.rs:1969` | STD-04 |
| `get_value` | 32.1.2.14 | 0..* | `src/interp.rs:1970` | STD-04 |
| `get_annotation_type_by_name` | 32.1.2.17 | 0..* | `src/interp.rs:1973` | STD-04 |
| `get_template_type_by_name` | 32.1.2.17 | 0..* | `src/interp.rs:1978` | STD-04 |
| `get_template_by_name` | 32.1.2.17 | 0..* | `src/interp.rs:1979` | STD-04 |
| `get_template_interface_by_name` | 32.1.2.17 | 0..* | `src/interp.rs:1980` | STD-04 |
| `get_user_template_types` | 32.1.2.17 | 0..* | `src/interp.rs:1985` | STD-04 |
| `get_user_templates` | 32.1.2.17 | 0..* | `src/interp.rs:1986` | STD-04 |
| `get_source_lines_count` | 32.1.3 | 0..* | `src/interp.rs:1988` | STD-04 |
| `get_added_interfaces` | 32.1.3 | 0..* | `src/interp.rs:1989` | STD-04 |
| `get_exact_subtype` | 32.1.3 | 0..* | `src/interp.rs:1990` | STD-04 |
| `get_instance_layers` | 32.1.3 | 0..* | `src/interp.rs:1991` | STD-04 |
| `get_layers` | 32.1.3 | 0..* | `src/interp.rs:1992` | STD-04 |
| `get_template_layer` | 32.1.3 | 0..* | `src/interp.rs:1993` | STD-04 |
| `get_actual_importer` | 32.1.3 | 0..* | `src/interp.rs:1994` | STD-04 |
| `is_top_module` | 32.1.3 | 0..* | `src/interp.rs:1995` | STD-04 |
| `get_full_file_name` | 32.1.3 | 0..* | `src/interp.rs:1996` | STD-04 |
| `get_file_age` | 32.1.3 | 0..* | `src/interp.rs:1997` | STD-04 |
| `value_to_type` | 32.1.4 | 2 | `src/interp.rs:1999` | STD-04 |
| `eval_exp_string` | 32.1.4 | 1 | `src/interp.rs:2000` | STD-04 |
| `insert_list_element` | 32.1.4 | 0..* | `src/interp.rs:2001` | STD-04 |
| `insert_list_element_unsafe` | 32.1.4 | 0..* | `src/interp.rs:2002` | STD-04 |
| `delete_list_element` | 32.1.4 | 0..* | `src/interp.rs:2003` | STD-04 |
| `delete_list_element_unsafe` | 32.1.4 | 0..* | `src/interp.rs:2004` | STD-04 |
| `get_field_of_unit_instance` | 32.1.4.6 | 1 | `src/interp.rs:2005` | STD-04 |
| `get_list_indices_of_unit_instance` | 32.1.4.6 | 1 | `src/interp.rs:2006` | STD-04 |
| `get_list_index_of_unit_instance` | 32.1.4.6 | 1 | `src/interp.rs:2007` | STD-04 |

## Recognized reflection-type construction stubs

Source: `src/builtins.rs`, `RECOGNIZED_REFLECTION_TYPES`; construction
dispatches through `src/interp.rs` and reports E0419. The four 32.2
iterator names belong to STD-05; the remaining 32.1 names belong to
the STD-04 reflection model.

| Name | Clause | Site | Task |
| --- | --- | --- | --- |
| `rf_object` | 32.1.2.3 | `src/builtins.rs:177` | STD-04 |
| `rf_struct` | 32.1.2.3 | `src/builtins.rs:178` | STD-04 |
| `rf_interface` | 32.1.2.3 | `src/builtins.rs:179` | STD-04 |
| `rf_struct_member` | 32.1.2.5.2 | `src/builtins.rs:181` | STD-04 |
| `rf_range_generated_field` | 32.1.2.5.4 | `src/builtins.rs:182` | STD-04 |
| `rf_on_method` | 32.1.2.5.8-32.1.2.5.10 | `src/builtins.rs:183` | STD-04 |
| `rf_on_event_method` | 32.1.2.5.8-32.1.2.5.10 | `src/builtins.rs:184` | STD-04 |
| `rf_on_event_path_method` | 32.1.2.5.8-32.1.2.5.10 | `src/builtins.rs:185` | STD-04 |
| `rf_event` | 32.1.2.5.11 | `src/builtins.rs:186` | STD-04 |
| `rf_check` | 32.1.2.5.13 | `src/builtins.rs:187` | STD-04 |
| `rf_interface_member` | 32.1.2.6-32.1.2.7 | `src/builtins.rs:189` | STD-04 |
| `rf_interface_method` | 32.1.2.6-32.1.2.7 | `src/builtins.rs:190` | STD-04 |
| `rf_like_struct` | 32.1.2.8.5 | `src/builtins.rs:192` | STD-04 |
| `rf_scalar` | 32.1.2.10 | `src/builtins.rs:194` | STD-04 |
| `rf_numeric` | 32.1.2.10 | `src/builtins.rs:195` | STD-04 |
| `rf_custom_numeric` | 32.1.2.10 | `src/builtins.rs:196` | STD-04 |
| `rf_annotation` | 32.1.2.13 | `src/builtins.rs:198` | STD-04 |
| `rf_non_repeatable_annotation` | 32.1.2.13 | `src/builtins.rs:199` | STD-04 |
| `rf_repeatable_annotation` | 32.1.2.13 | `src/builtins.rs:200` | STD-04 |
| `rf_template_type` | 32.1.2.14 | `src/builtins.rs:202` | STD-04 |
| `rf_template` | 32.1.2.14 | `src/builtins.rs:203` | STD-04 |
| `rf_template_instance` | 32.1.2.14 | `src/builtins.rs:204` | STD-04 |
| `rf_template_interface` | 32.1.2.14 | `src/builtins.rs:205` | STD-04 |
| `rf_template_interface_instance` | 32.1.2.14 | `src/builtins.rs:206` | STD-04 |
| `rf_template_numeric` | 32.1.2.14 | `src/builtins.rs:207` | STD-04 |
| `rf_template_numeric_instance` | 32.1.2.14 | `src/builtins.rs:208` | STD-04 |
| `rf_template_parameter` | 32.1.2.14 | `src/builtins.rs:209` | STD-04 |
| `rf_type_template_parameter` | 32.1.2.14 | `src/builtins.rs:210` | STD-04 |
| `rf_value_template_parameter` | 32.1.2.14 | `src/builtins.rs:211` | STD-04 |
| `rf_template_instance_parameter` | 32.1.2.14 | `src/builtins.rs:212` | STD-04 |
| `rf_type_template_instance_parameter` | 32.1.2.14 | `src/builtins.rs:213` | STD-04 |
| `rf_value_template_instance_parameter` | 32.1.2.14 | `src/builtins.rs:214` | STD-04 |
| `rf_manager` | 32.1.2.17 | `src/builtins.rs:216` | STD-04 |
| `rf_definition_element` | 32.1.3 | `src/builtins.rs:218` | STD-04 |
| `rf_struct_layer` | 32.1.3 | `src/builtins.rs:219` | STD-04 |
| `rf_template_layer` | 32.1.3 | `src/builtins.rs:220` | STD-04 |
| `rf_template_instance_layer` | 32.1.3 | `src/builtins.rs:221` | STD-04 |
| `rf_module` | 32.1.3 | `src/builtins.rs:222` | STD-04 |
| `rf_type` | 32.1.4 | `src/builtins.rs:224` | STD-04 |
| `instance_path_item` | 32.2 | `src/builtins.rs:228` | STD-05 |
| `unit_instance_iterator` | 32.2 | `src/builtins.rs:229` | STD-05 |
| `unit_and_port_instance_iterator` | 32.2 | `src/builtins.rs:230` | STD-05 |
| `port_instance_iterator` | 32.2 | `src/builtins.rs:231` | STD-05 |

This inventory does not claim to enumerate every other diagnostic or
approximation in the repository.
