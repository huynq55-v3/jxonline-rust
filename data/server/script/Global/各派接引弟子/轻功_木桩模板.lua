-- Mộc Cọc luyện Khinh Công (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

function learn()
	if GetTask(33) == 2 then
		SetTaskTemp(28, GetTaskTemp(28) + 1)
	end
end
