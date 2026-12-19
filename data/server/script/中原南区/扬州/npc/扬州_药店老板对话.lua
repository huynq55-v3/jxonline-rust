-- 中原南区 扬州府 药店老板对话（五毒40级任务）
-- Update：Dan_Deng 加入五毒任务（2003-10-12）

function main()
	UTask_wu = GetTask(10)
	if (UTask_wu == 40*256+10) and (HaveItem(142) == 0) then		--任务中
		Say("Giá dược liệu quý Xạ Hương hôm nay là 500 lượng thôi!",
			3,
			"Mua Xạ Hương/L40_buy_yes",
			"Giao dịch/yes",
			"Không giao dịch/no")
	else
		Say("Chỗ tôi đây dược liệu gì cũng có, có bệnh thì khỏi bệnh, không bệnh khỏe người, bán thuốc đúng giá không lừa gạt, ngài mua một ít chứ?",
			2,
			"Giao dịch/yes",
			"Không giao dịch/no")
	end
end;

function L40_buy_yes()
	if (GetCash() >= 500) then
		Pay(500)
		AddEventItem(142)
		AddNote("Mua được Xạ Hương.")
		Msg2Player("Mua được Xạ Hương.")
	else
		Talk(1,"","Giá vậy cũng mua không nổi, đi ra cho ta làm ăn!")
	end
end;

function yes()
Sale(6);  			--弹出交易框
end;

function no()
end;
