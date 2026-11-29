<?php
namespace App\Models;

use Foo\Bar as Baz;

/**
 * A user.
 *
 * @param string $name The name.
 */
final class User
{
    public string $name = 'none';
    const A = 1, B = 2;

    public function greet(int $count, ...$rest): string
    {
        $total = 0; // a comment
        $message = "Hi $name, {$this->name} and \"quoted\"";
        $pattern = '{^\d+\\\\}';
        foreach ($rest as $key => $value) {}
        # another comment
        return <<<EOT
          Hello $who
          EOT;
    }
}
enum Status { case Active; }
require __DIR__ . '/vendor/autoload.php';
