// SPDX-License-Identifier: GPL-2.0
#include <linux/module.h>
#include <linux/kernel.h>
#include "susfs.h"

int susfs_imports_guard(void)
{
	return 0;
}

int __nocfi susfs_imports_crosscheck(void)
{
	return 0;
}
