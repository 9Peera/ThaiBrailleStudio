# Chinese pinyin and word data

`pinyin.tsv.gz` (characters and phrases with their pinyin, tones as numbers) is built by
`tools/zh_pinyin.py` from the data of **pypinyin** 0.55.0 (https://github.com/mozillazg/python-pinyin), whose
character readings come from **pinyin-data** (https://github.com/mozillazg/pinyin-data) and phrase readings
from **phrase-pinyin-data** (https://github.com/mozillazg/phrase-pinyin-data), all published under the MIT
License:

> The MIT License (MIT)
>
> Copyright (c) 2016 mozillazg, 闲耘 <hotoo.cn@gmail.com>
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
> documentation files (the "Software"), to deal in the Software without restriction, including without
> limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the
> Software, and to permit persons to whom the Software is furnished to do so, subject to the following
> conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial
> portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
> TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
> THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
> CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
> DEALINGS IN THE SOFTWARE.

The phrase readings of pypinyin write the tone changes of 一 and 不; Chinese braille (国家通用盲文方案) writes
the tones of the characters themselves, so the program uses yī and bù for them.

`words.tsv.gz` (words and how often they occur, for writing words apart — 分词连写) is built by the same script
from the dictionary of **jieba** 0.42.1 (https://github.com/fxsjy/jieba), MIT License, Copyright (c) 2013 Sun
Junyi, under the same terms as above: words seen five times or more, and every single character.
