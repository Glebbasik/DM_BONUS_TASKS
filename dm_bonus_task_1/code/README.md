# Код к бонусам ДЗ №1

Команды ниже запускаются из этой папки. Используйте Rust с Cargo. Сборка проверена на Rust 1.85.

```sh
cargo run --locked --release --bin task_a
cargo run --locked --release --bin task_a -- old 3 'A-B' 'A'
cargo run --locked --release --bin task_a -- fast 3 'A ∩ (B ∪ C)' '(A ∩ B) ∪ (A ∩ C)'
cargo run --locked --release --bin task_a -- fast 3 'A | B)' 'A'
cargo run --locked --release --bin task_a -- bench
```

Старый режим проверяет все присваивания подмножеств, быстрый — биты одного элемента. Пустой универсум поддержан в обоих режимах. Встроенные примеры запускаются без аргументов. Последний замер выполняет свыше четырёх миллиардов проверок. Значения в PDF берутся из `benchmark.csv`. Для перезаписи таблицы своими замерами добавьте к команде `bench` перенаправление `> benchmark.csv` и пересоберите PDF.

Регулятор считает с точными рациональными числами.

```sh
cargo run --locked --release --bin task_b
cargo run --locked --release --bin task_b -- 0.25 0.8
```

Без аргументов выводятся три сценария из решения, промежуточные результаты и проверка восстановления по срезам.
