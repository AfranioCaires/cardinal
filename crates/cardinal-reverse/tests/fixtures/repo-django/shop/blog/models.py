from django.conf import settings
from django.db import models


class Tag(models.Model):
    name = models.CharField("label", max_length=30, primary_key=True)


class Post(models.Model):
    author = models.ForeignKey(
        settings.AUTH_USER_MODEL,
        on_delete=models.CASCADE,
    )
    title = models.CharField(max_length=200)
    body = models.TextField(null=True, blank=True)
    price = models.DecimalField(max_digits=8, decimal_places=2)
    tags = models.ManyToManyField(Tag)

    class Meta:
        db_table = "posts"
        unique_together = ("author", "title")
