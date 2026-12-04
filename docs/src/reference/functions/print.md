# `print`

Prints values while the recipe is read: a way to see what a recipe
computes while you write it.

```nux
print(value, ...)
```

Takes any number of values, of any type, and prints each on its own line.
Returns `null`.

```nux
let host = host_version("python3");
print(host);                 // 3.13.5
```

Recipes are read by every command, `nux status` included, so remove
`print` calls once the recipe works.
