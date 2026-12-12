# kit-table

List pages for the console: one table component plus the bar above it and the pager below.

- `DataTable<T: TableRow>` renders display rows `T` (build them with everything a cell shows, such as the team's name next to its ID). `columns` are `Column::new(key, label, cell_fn)`, with `.sorted(compare)` for a sortable header and `.end()` for numbers and `.low()` for columns phones can do without (secret hints, last used, expiry). Below 900px the first column and the row actions stay pinned while the rest scroll; below 640px `.low()` columns hide. `rows: None` shows skeleton rows, an empty `Vec` shows `empty` (an `EmptyState` from [kit-core](../kit-core) with the create action). `onopen` makes every row clickable, usually navigating to `Resource::X.detail(id)` from [paths](../paths); keep a real `Link` in the first cell for keyboard and middle-click users. Sorting reorders the loaded page.
- `RowActions` is the trailing cell: a pencil linking to the edit page and an overflow menu of `MenuItem`s (`.danger()` for revoke or delete).
- `OverflowMenu` is that menu on its own. Detail headers pass `bordered: true` and put Revoke and Delete in it, so Edit is the only coloured button. Clicks inside it never open the row.
- `HeaderActions` lays out a detail header: `secondary` buttons, the one `primary` (Edit) and the ⋯ `menu`. Below 560px the secondary buttons fold into ⋯, so Edit and ⋯ always share a row on phones.
- `FilterBar` holds a `SearchInput` and `FilterSelect`s on the left and a count on the right.
- `use_search` debounces the search box and resets the page to 1.
- `Pager` shows "1–50 of 112" with previous and next, and hides itself on a single page.

The keys list in [view-keys](../view-keys) is the reference page.
