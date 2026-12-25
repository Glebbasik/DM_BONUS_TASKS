# Код к бонусам ДЗ №4

Команды ниже запускаются из этой папки. Используйте Rust с Cargo. Сборка проверена на Rust 1.85.

Резолвер читает ревизии и строки книги из `book.json`. В `requires` и `forbids` поддерживаются точная версия `eq` и включительные границы `min` и `max`. Версии сравниваются как кортежи числовых компонентов, например `(1, 10) > (1, 2)`. Для ограничения числа чертежей можно передать `--limit 4`.

```sh
cargo run --locked --release --bin task_b -- book.json --require smelter=1.0
cargo run --locked --release --bin task_b -- book.json --require smelter=1.0 --require station=1.0
cargo run --locked --release --bin task_b -- book.json --require smelter=1.0 --forbid inserter=1.0
```

Декодер проверяет пять управляющих сигналов и выводит поля слова. Без аргумента декодируется пример из условия.

```sh
cargo run --locked --release --bin task_c
cargo run --locked --release --bin task_c -- 0x00832283
```
